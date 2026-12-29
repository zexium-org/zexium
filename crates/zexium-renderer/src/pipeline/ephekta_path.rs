//! ephekta経路（段5 sliceB）。
//!
//! 入出力はngpuテクスチャ。読み戻しはcompute、書き戻しは
//! `Queue::write_texture`。ephektaチェーンはホストのngpu
//! デバイス／キューを共有する（別デバイス生成をしない）。

use super::*;
use ngpu::api::Texture;

impl RenderEngine {
    /// ephektaチェーンを遅延初期化する。失敗時はNoneのまま従来経路へ。
    fn ensure_ephekta_chain(&mut self) -> bool {
        if self.ephekta_chain.is_some() {
            return true;
        }
        if std::env::var_os("ZEXIUM_NO_EPHEKTA").is_some() {
            return false;
        }
        match zexium_ephekta::EphektaChain::with_device(self.device.clone(), self.queue.clone()) {
            Ok(chain) => {
                self.ephekta_chain = Some(chain);
                true
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] ephekta初期化失敗: %{arg0}",
                        arg0 = err.to_string()
                    )
                );
                false
            }
        }
    }

    /// エフェクト列をephektaで実行し、結果をoutテクスチャへ書く。
    /// 未写像エフェクト・失敗時はfalse（呼び出し側で従来経路）。
    pub(super) fn run_effect_chain_ephekta(
        &mut self,
        effects: &[(String, HashMap<String, f64>)],
        in_texture: &Texture,
        out_texture: &Texture,
        width: u32,
        height: u32,
    ) -> bool {
        let chain: Vec<(String, HashMap<String, f32>)> = effects
            .iter()
            .map(|(id, params)| {
                (
                    id.clone(),
                    params.iter().map(|(k, v)| (k.clone(), *v as f32)).collect(),
                )
            })
            .collect();
        if !zexium_ephekta::chain_mappable(&chain) {
            return false;
        }
        if !self.ensure_ephekta_chain() {
            return false;
        }
        let flat = self.read_texture_f32(in_texture, width, height);
        let pixels: Vec<[f32; 4]> = flat
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect();
        let Some(executor) = self.ephekta_chain.as_ref() else {
            return false;
        };
        let result = match executor.run([width, height], &pixels, &chain) {
            Ok(result) => result,
            Err(err) => {
                eprintln!(
                    "{}",
                    t!("[Zexium] ephekta実行失敗: %{arg0}", arg0 = err.to_string())
                );
                return false;
            }
        };
        let mut bytes = Vec::with_capacity(result.len() * 8);
        for px in &result {
            for value in px {
                bytes.extend_from_slice(&half::f16::from_f32(*value).to_le_bytes());
            }
        }
        self.queue
            .write_texture(
                out_texture,
                &bytes,
                &ngpu::api::TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            )
            .is_ok()
    }
}
