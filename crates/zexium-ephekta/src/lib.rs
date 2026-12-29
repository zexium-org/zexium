//! ephekta接続層（段5縦切り）。
//!
//! rendererのエフェクトチェーンのうち、ephekta `Effect` へ写像できる
//! ものを ephekta 経由で実行する。受け渡しはCPUピクセル
//! （f32 RGBA、`EphektaChain::run`）と、外部ハンドルのゼロコピー
//! import（`EphektaChain::run_imported`）の2経路。デバイスは
//! ホスト共有（`EphektaChain::with_device`）が本線で、独自取得は
//! フォールバック。
//!
//! # プラグインABI → ngpu import 設計
//!
//! 現行 `AcceleratorHandleV2`（shared-abi）は生ポインタ
//! （device_ptr/queue_ptr、version=1）で、プラグインがwgpu-halの
//! ネイティブハンドルを直接触る前提になっている。ngpu移行後は
//! ポインタを渡さず、ホストが所有する ngpu Device 上で
//! ephekta が合成し、プラグインには次を渡す形にする:
//!
//! - `AcceleratorHandleV2` version=2: backend_kind は維持し、
//!   device_ptr/queue_ptr は廃止。代わりにホスト側コールバック
//!   （import/export）へのハンドルIDを持つ。
//! - テクスチャ受け渡しは `ephekta::ImportedTexture` /
//!   `ImportedFrame`（dma-buf / Win32Shared / IOSurface）と
//!   ngpu `ExternalHandle` / `ExternalFence` で行い、
//!   プラグインは外部ハンドル経由でのみ画像に触れる。
//! - 同期は `ExternalFence`（acquire）と ngpu `SubmissionIndex`
//!   で行い、生キューへの直接submitは禁止する。
//!
//! 互換は切る方針（2026-12-28決定）のため、version=1 の
//! プラグインはABI v2移行で読み込みを拒否する（実施済み）。

use std::collections::HashMap;

use ephekta::ngpu::api::{
    Instance, RequestAdapterOptions, RuntimeDescriptor, Texture, TextureDataLayout, TextureDesc,
    TextureFlags, TextureFormat, TextureKind,
};
use ephekta::{
    Blend, ColorMeta, Effect, Ephekta, FrameDesc, ImportedTexture, LayerSource, Output, ToneMap,
    Transform,
};

pub use ephekta::VideoFormat;
/// ホストと共有する ngpu デバイス／キューと、ゼロコピー入力の
/// 外部ハンドル。呼び出し側が型を名指しできるよう再公開する。
pub use ephekta::ngpu::api::{Device, ExternalHandle, Queue};

/// 写像可能なエフェクトID一覧。
pub const MAPPED_EFFECTS: &[&str] = &[
    "chromatic_aberration",
    "radial_blur",
    "directional_blur",
    "lens_blur",
    "color_correction",
];

fn param(params: &HashMap<String, f32>, key: &str, default: f32) -> f32 {
    params.get(key).copied().unwrap_or(default)
}

/// Zexiumエフェクト1件を ephekta Effect 列へ写像する。
/// 写像できない場合は None（従来wgpu経路へフォールバック）。
#[must_use]
pub fn map_effect(id: &str, params: &HashMap<String, f32>) -> Option<Vec<Effect>> {
    match id {
        "chromatic_aberration" => Some(vec![Effect::ChromaticAberration {
            amount: param(params, "shift", 4.0),
        }]),
        "radial_blur" => Some(vec![Effect::RadialBlur {
            center: [
                param(params, "center_x", 0.5),
                param(params, "center_y", 0.5),
            ],
            strength: (param(params, "strength", 10.0) / 100.0).clamp(0.0, 1.0),
            samples: 32,
        }]),
        "directional_blur" => Some(vec![Effect::DirectionalBlur {
            angle: param(params, "angle", 0.0).to_radians(),
            length: param(params, "distance", 10.0),
            samples: 32,
        }]),
        "lens_blur" => Some(vec![Effect::GaussianBlur {
            sigma: param(params, "radius", 4.0).clamp(0.01, 64.0),
        }]),
        "color_correction" => {
            let brightness = param(params, "brightness", 0.0);
            let contrast = param(params, "contrast", 0.0);
            let saturation = param(params, "saturation", 0.0);
            let hue = param(params, "hue", 0.0);
            let gain = (1.0 + contrast).max(0.0);
            Some(vec![
                Effect::Grade {
                    lift: [brightness; 3],
                    gamma: [1.0; 3],
                    gain: [gain; 3],
                    saturation: (1.0 + saturation).max(0.0),
                },
                Effect::Hsl {
                    hue_shift: hue,
                    saturation: 1.0,
                    lightness: 0.0,
                    hue_center: 0.0,
                    hue_width: 360.0,
                },
            ])
        }
        _ => None,
    }
}

/// チェーン全体が写像可能か。
#[must_use]
pub fn chain_mappable(chain: &[(String, HashMap<String, f32>)]) -> bool {
    !chain.is_empty()
        && chain
            .iter()
            .all(|(id, params)| map_effect(id, params).is_some())
}

/// ephekta実行器。ngpuデバイスを所有し、遅延初期化する。
pub struct EphektaChain {
    device: Device,
    queue: Queue,
    fx: Ephekta,
}

impl EphektaChain {
    /// ngpuデバイスを取得して初期化する。GPUが無い環境では Err。
    ///
    /// # Errors
    /// アダプタ／デバイス取得、ephekta初期化の失敗。
    pub fn new() -> Result<Self, String> {
        let instance = Instance::new().map_err(|e| format!("{e}"))?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions::default())
            .map_err(|e| format!("{e}"))?;
        let runtime = adapter
            .request_runtime(&RuntimeDescriptor::default())
            .map_err(|e| format!("{e}"))?;
        let (device, queue) = Device::new(runtime).map_err(|e| format!("{e}"))?;
        Self::with_device(device, queue)
    }

    /// ホストが所有する ngpu デバイス／キューを共有して初期化する。
    ///
    /// `Device`／`Queue` のクローンは同一ランタイム／コンテキストを
    /// 指すため、ホスト側はクローンを渡し、元の所有権を保持できる。
    /// ゼロコピー入力（[`Self::run_imported`]）は、外部ハンドルが
    /// このデバイスと互換な画像を指す場合にのみ成立する。
    ///
    /// # Errors
    /// ephekta初期化の失敗。
    pub fn with_device(device: Device, queue: Queue) -> Result<Self, String> {
        let fx = Ephekta::new(&device, &queue).map_err(|e| format!("{e}"))?;
        Ok(Self { device, queue, fx })
    }

    /// 共有中の ngpu デバイス（ホスト側クローン取得用）。
    #[must_use]
    pub const fn device(&self) -> &Device {
        &self.device
    }

    /// 共有中の ngpu キュー（ホスト側クローン取得用）。
    #[must_use]
    pub const fn queue(&self) -> &Queue {
        &self.queue
    }

    /// f32 RGBAピクセルへチェーンを適用して返す。
    ///
    /// # Errors
    /// サイズ不一致、テクスチャ生成・アップロード、ephekta実行の失敗。
    pub fn run(
        &self,
        size: [u32; 2],
        pixels: &[[f32; 4]],
        chain: &[(String, HashMap<String, f32>)],
    ) -> Result<Vec<[f32; 4]>, String> {
        if pixels.len() != (size[0] * size[1]) as usize {
            return Err("pixel count mismatch".to_string());
        }
        let texture = self
            .device
            .create_texture(&TextureDesc {
                label: Some("zexium-ephekta-input"),
                width: size[0],
                height: size[1],
                format: TextureFormat::Rgba32Float,
                kind: TextureKind::DirectInterpolated,
                flags: TextureFlags::COPY_SRC,
                mip_levels: 1,
            })
            .map_err(|e| format!("{e}"))?;
        let mut raw = Vec::with_capacity(pixels.len() * 16);
        for px in pixels {
            for v in px {
                raw.extend_from_slice(&v.to_le_bytes());
            }
        }
        self.queue
            .write_texture(
                &texture,
                &raw,
                &TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width: size[0],
                    height: size[1],
                },
            )
            .map_err(|e| format!("{e}"))?;
        self.execute(size, &texture, ColorMeta::linear709(), chain)
    }

    /// 外部ハンドル（dma-buf / Win32Shared / IOSurface）の画像へ
    /// チェーンを適用して返す。CPUアップロードは行わない。
    ///
    /// ハンドルは `size` の `Rgba32Float`・linear Rec.709 画像を
    /// 指す前提（[`Self::run`] の入力と同一条件）。画像の所有権は
    /// 呼び出し側に残り、本関数の完了まで解放・再利用してはならない。
    /// 生産側の完了フェンス待ち（acquire）は未対応で、画像は
    /// 呼び出し時点で読み取り可能でなければならない。
    ///
    /// # Errors
    /// サイズ0、外部import非対応・失敗、ephekta実行の失敗。
    pub fn run_imported(
        &self,
        size: [u32; 2],
        handle: &ExternalHandle,
        chain: &[(String, HashMap<String, f32>)],
    ) -> Result<Vec<[f32; 4]>, String> {
        let imported = ImportedTexture::new(
            &self.device,
            size,
            TextureFormat::Rgba32Float,
            ColorMeta::linear709(),
            handle,
            None,
        )
        .map_err(|e| format!("{e}"))?;
        self.execute(size, imported.texture(), imported.meta(), chain)
    }

    fn execute(
        &self,
        size: [u32; 2],
        texture: &Texture,
        meta: ColorMeta,
        chain: &[(String, HashMap<String, f32>)],
    ) -> Result<Vec<[f32; 4]>, String> {
        let desc = FrameDesc::new(size)
            .with_output(Output::Linear)
            .with_tone_map(ToneMap::None);
        let mut frame = self.fx.begin(desc).map_err(|e| format!("{e}"))?;
        frame
            .layer(
                LayerSource::Rgba(texture),
                meta,
                Transform::identity(),
                Blend::Normal,
                1.0,
            )
            .map_err(|e| format!("{e}"))?;
        for (id, params) in chain {
            let effects = map_effect(id, params).ok_or_else(|| format!("unmapped: {id}"))?;
            for effect in effects {
                frame.effect(effect).map_err(|e| format!("{e}"))?;
            }
        }
        let out = frame.finish().map_err(|e| format!("{e}"))?;
        out.read_pixels(&self.fx).map_err(|e| format!("{e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_effects_resolve() {
        for id in MAPPED_EFFECTS {
            assert!(map_effect(id, &HashMap::new()).is_some(), "{id}");
        }
        assert!(map_effect("mosaic", &HashMap::new()).is_none());
    }

    #[test]
    fn chain_mappable_requires_all() {
        let ok = vec![("lens_blur".to_string(), HashMap::new())];
        assert!(chain_mappable(&ok));
        let ng = vec![
            ("lens_blur".to_string(), HashMap::new()),
            ("mosaic".to_string(), HashMap::new()),
        ];
        assert!(!chain_mappable(&ng));
        assert!(!chain_mappable(&[]));
    }

    #[test]
    fn gpu_chain_runs_or_skips() {
        let Ok(chain) = EphektaChain::new() else {
            return;
        };
        let pixels = vec![[0.5, 0.25, 0.125, 1.0]; 64];
        let effects = vec![("color_correction".to_string(), HashMap::new())];
        let out = chain.run([8, 8], &pixels, &effects).expect("run");
        assert_eq!(out.len(), 64);
    }

    #[test]
    fn with_device_shares_host_device_or_skips() {
        let Ok(host) = EphektaChain::new() else {
            return;
        };
        let shared = EphektaChain::with_device(host.device().clone(), host.queue().clone())
            .expect("with_device");
        let pixels = vec![[0.5, 0.25, 0.125, 1.0]; 64];
        let effects = vec![("color_correction".to_string(), HashMap::new())];
        let out = shared.run([8, 8], &pixels, &effects).expect("run");
        assert_eq!(out.len(), 64);
    }

    #[cfg(unix)]
    #[test]
    fn run_imported_rejects_bogus_handle_or_skips() {
        use std::os::fd::{FromRawFd, IntoRawFd};

        use ephekta::ngpu::api::DmaBufPlane;

        let Ok(chain) = EphektaChain::new() else {
            return;
        };
        // dma-bufでないfd（/dev/null）はimportで拒否されるはず。
        let file = std::fs::File::open("/dev/null").expect("open /dev/null");
        // SAFETY: 直前に開いたfdの所有権をOwnedFdへ移す。
        let fd = unsafe { std::os::fd::OwnedFd::from_raw_fd(file.into_raw_fd()) };
        let handle = ExternalHandle::DmaBuf {
            fds: vec![fd],
            modifier: 0,
            planes: vec![DmaBufPlane {
                fd_index: 0,
                offset: 0,
                row_pitch: 8 * 16,
            }],
        };
        let effects = vec![("color_correction".to_string(), HashMap::new())];
        assert!(chain.run_imported([8, 8], &handle, &effects).is_err());
    }
}

/// HWデコード面／平面フレームのephekta受け渡し（段6）。
impl EphektaChain {
    /// 外部ハンドル（dma-buf / Win32Shared / IOSurface）のHWデコード面を
    /// ephekta `ImportedFrame` でゼロコピーimportし、sRGB RGBA16F
    /// テクスチャへ合成して返す。CPUコピーは行わない。
    /// ハンドルの所有権は呼び出し側に残り、本関数の完了まで
    /// 解放・再利用してはならない（import自体は参照を複製する）。
    ///
    /// # Errors
    /// サイズ0・奇数、外部import非対応・失敗、ephekta実行の失敗。
    pub fn composite_imported(
        &self,
        format: ephekta::VideoFormat,
        size: [u32; 2],
        meta: ColorMeta,
        handle: &ExternalHandle,
    ) -> Result<Texture, String> {
        let imported = ephekta::ImportedFrame::new(&self.device, format, size, meta, handle, None)
            .map_err(|e| format!("{e}"))?;
        self.composite_planar(imported.frame(), imported.meta())
    }

    /// 平面フレーム（NV12/YUV420P/P010）をephektaで合成し、
    /// sRGB RGBA16Fテクスチャを返す。10bit超・4:4:4相当の
    /// 色変換はephekta側の行列／レンジ処理に委ねる。
    ///
    /// # Errors
    /// テクスチャ生成、ephekta実行の失敗。
    pub fn composite_planar(
        &self,
        frame: &ephekta::PlanarVideoFrame,
        meta: ColorMeta,
    ) -> Result<Texture, String> {
        let size = [frame.width(), frame.height()];
        let target = self
            .device
            .create_texture(&TextureDesc {
                label: Some("zexium-ephekta-media"),
                width: size[0].max(1),
                height: size[1].max(1),
                format: TextureFormat::Rgba16Float,
                kind: TextureKind::DirectInterpolated,
                flags: TextureFlags::COPY_SRC,
                mip_levels: 1,
            })
            .map_err(|e| format!("{e}"))?;
        let desc = FrameDesc::new(size)
            .with_output(Output::SdrSrgb)
            .with_tone_map(ToneMap::None);
        let mut fx_frame = self.fx.begin(desc).map_err(|e| format!("{e}"))?;
        fx_frame
            .layer(
                LayerSource::Video(frame),
                meta,
                Transform::identity(),
                Blend::Normal,
                1.0,
            )
            .map_err(|e| format!("{e}"))?;
        fx_frame.finish_to(&target).map_err(|e| format!("{e}"))?;
        Ok(target)
    }
}

/// media側の色メタ（行列ID: 0=BT601, 1=BT709, 2=BT2020、
/// レンジ: 0=limited, 1=full）をephekta `ColorMeta` へ写像する。
#[must_use]
pub fn video_color_meta(color_matrix: u32, color_range: u32) -> ColorMeta {
    use ephekta::{Matrix, Primaries, Range, Transfer};
    let (primaries, matrix) = match color_matrix {
        0 => (Primaries::Bt601, Matrix::Bt601),
        2 => (Primaries::Bt2020, Matrix::Bt2020Ncl),
        _ => (Primaries::Bt709, Matrix::Bt709),
    };
    ColorMeta::bt709_limited()
        .with_primaries(primaries)
        .with_transfer(Transfer::Bt709)
        .with_range(if color_range == 1 {
            Range::Full
        } else {
            Range::Limited
        })
        .with_matrix(matrix)
}
