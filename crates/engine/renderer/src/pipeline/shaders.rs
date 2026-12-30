//! ngpuパイプライン生成（段5 sliceB）。
//!
//! wgpu版（Slangモジュール生成・BindGroupLayout前提のパイプライン）は
//! 削除した。内蔵シェーダはngpu形式のSlangを直接埋め込み、
//! `bindlessスロットは宣言名でマージされる（bind_layouts参照`）。
//!
//! ABI v2: オブジェクトプラグインが公開するSlangがあればそれを使い、
//! 無ければ内蔵shapeシェーダで描画する。エフェクトはdraw.rs参照。

use super::{ActiveObject, HashMap, MediaFrame, registry};
use ngpu::api::{
    BlendComponent, BlendFactor, BlendOp, BlendState, ColorTargetState, ColorWrites,
    CompareFunction, ComputePipeline, ComputePipelineDesc, DepthFormat, DepthStencilState,
    PrimitiveTopology, RenderPipeline, RenderPipelineDesc, SampleCount, ShaderDesc, ShaderModule,
    TextureFormat, VertexBufferLayout,
};
use zexium_foundation::components::BlendMode;

mod sources;

use sources::{
    CLIP_COMPOSITE_SLANG, COMPOSITE_SLANG, MEDIA_SLANG, READBACK_SLANG, STANDARD_SLANG, VIDEO_SLANG,
};

pub(super) const BLEND_VARIANT_COUNT: usize = 9;

pub(super) fn blend_state_for(mode: BlendMode) -> BlendState {
    let alpha = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        op: BlendOp::Add,
    };
    let c = |src_factor, dst_factor, op| BlendComponent {
        src_factor,
        dst_factor,
        op,
    };
    let color = match mode {
        BlendMode::Normal | BlendMode::Overlay => c(
            BlendFactor::SrcAlpha,
            BlendFactor::OneMinusSrcAlpha,
            BlendOp::Add,
        ),
        BlendMode::Add => c(BlendFactor::SrcAlpha, BlendFactor::One, BlendOp::Add),
        BlendMode::Multiply => c(
            BlendFactor::DstColor,
            BlendFactor::OneMinusSrcAlpha,
            BlendOp::Add,
        ),
        BlendMode::Screen => c(
            BlendFactor::OneMinusDstColor,
            BlendFactor::One,
            BlendOp::Add,
        ),
        BlendMode::Darken => c(BlendFactor::One, BlendFactor::One, BlendOp::Min),
        BlendMode::Lighten => c(BlendFactor::One, BlendFactor::One, BlendOp::Max),
        BlendMode::Difference => c(BlendFactor::One, BlendFactor::One, BlendOp::ReverseSubtract),
        BlendMode::Exclusion => c(
            BlendFactor::OneMinusDstColor,
            BlendFactor::OneMinusSrcColor,
            BlendOp::Add,
        ),
    };
    BlendState { color, alpha }
}

pub(super) fn blend_variants<T, F: Fn(usize, BlendState) -> T>(
    build: F,
) -> [T; BLEND_VARIANT_COUNT] {
    std::array::from_fn(|i| {
        let mode = match i {
            0 => BlendMode::Normal,
            1 => BlendMode::Add,
            2 => BlendMode::Multiply,
            3 => BlendMode::Screen,
            4 => BlendMode::Overlay,
            5 => BlendMode::Darken,
            6 => BlendMode::Lighten,
            7 => BlendMode::Difference,
            _ => BlendMode::Exclusion,
        };
        build(i, blend_state_for(mode))
    })
}

fn create_shader(device: &ngpu::api::Device, label: &str, source: &str) -> ShaderModule {
    device
        .create_shader(&ShaderDesc {
            label: Some(label),
            source,
            gpu_types: &[],
        })
        .unwrap_or_else(|err| {
            panic!(
                "{}",
                t!(
                    "[Zexium] シェーダ生成失敗: %{arg0}",
                    arg0 = format!("{label}: {err}")
                )
            )
        })
}

fn build_render_pipeline(
    device: &ngpu::api::Device,
    shader: &ShaderModule,
    blend: Option<BlendState>,
    depth_write: bool,
) -> RenderPipeline {
    device
        .create_render_pipeline(&RenderPipelineDesc {
            vertex: shader,
            fragment: shader,
            vertex_layout: VertexBufferLayout::empty(),
            topology: PrimitiveTopology::TriangleList,
            targets: &[ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend,
                write_mask: ColorWrites::ALL,
            }],
            depth_stencil: Some(DepthStencilState {
                format: DepthFormat::Depth32Float,
                depth_write_enabled: depth_write,
                depth_compare: CompareFunction::LessEqual,
            }),
            sample_count: SampleCount::X1,
        })
        .expect(&t!("レンダーパイプライン生成失敗"))
}

fn build_blend_pipelines(
    device: &ngpu::api::Device,
    label: &str,
    source: &str,
    depth_write: bool,
) -> [RenderPipeline; BLEND_VARIANT_COUNT] {
    let shader = create_shader(device, label, source);
    blend_variants(|_, blend| build_render_pipeline(device, &shader, Some(blend), depth_write))
}

/// 標準オブジェクト（shape）パイプライン。プラグインSlangの代替として
/// 内蔵shapeシェーダを使う。頂点数はプラグイン申告値を保持する。
pub(super) fn build_standard_pipelines(
    device: &ngpu::api::Device,
) -> HashMap<u32, ([RenderPipeline; BLEND_VARIANT_COUNT], u32)> {
    let fallback = build_blend_pipelines(device, "Standard Object", STANDARD_SLANG, true);
    registry()
        .iter()
        .filter_map(|plugin| {
            let vertex_count = unsafe { (plugin.vtable.vertex_count)() };
            if vertex_count == 0 {
                return None;
            }
            // ABI v2: プラグイン公開Slangがあればそれをコンパイルする。
            let slang = unsafe { (plugin.vtable.slang)() };
            let slang = unsafe { slang.as_slice() };
            let pipelines = if slang.is_empty() {
                fallback.clone()
            } else {
                let source = String::from_utf8_lossy(slang).into_owned();
                let wrapped = super::plugin_effect::wrap_object_slang(&source);
                match device.create_shader(&ShaderDesc {
                    label: Some(&plugin.stable_id),
                    source: &wrapped,
                    gpu_types: &[],
                }) {
                    Ok(shader) => blend_variants(|_, blend| {
                        build_render_pipeline(device, &shader, Some(blend), true)
                    }),
                    Err(err) => {
                        eprintln!(
                            "[Zexium] オブジェクトSlang生成失敗 {}: {err}",
                            plugin.stable_id
                        );
                        fallback.clone()
                    }
                }
            };
            Some((plugin.kind_id, (pipelines, vertex_count)))
        })
        .collect()
}

pub(super) fn build_media_pipelines(
    device: &ngpu::api::Device,
) -> [RenderPipeline; BLEND_VARIANT_COUNT] {
    build_blend_pipelines(device, "Media Object", MEDIA_SLANG, false)
}

pub(super) fn build_video_pipelines(
    device: &ngpu::api::Device,
) -> [RenderPipeline; BLEND_VARIANT_COUNT] {
    build_blend_pipelines(device, "Video Object", VIDEO_SLANG, false)
}

pub(super) fn build_composite_pipelines(
    device: &ngpu::api::Device,
) -> [RenderPipeline; BLEND_VARIANT_COUNT] {
    build_blend_pipelines(device, "Composite", COMPOSITE_SLANG, false)
}

pub(super) fn build_clip_composite_pipelines(
    device: &ngpu::api::Device,
) -> [RenderPipeline; BLEND_VARIANT_COUNT] {
    build_blend_pipelines(device, "Clip Composite", CLIP_COMPOSITE_SLANG, false)
}

pub(super) fn build_readback_pipeline(device: &ngpu::api::Device) -> ComputePipeline {
    let shader = create_shader(device, "Texture Readback", READBACK_SLANG);
    device
        .create_compute_pipeline(&ComputePipelineDesc {
            label: Some("Texture Readback"),
            shader: &shader,
        })
        .expect(&t!("computeパイプライン生成失敗"))
}

pub(super) enum EffectObjectDrawKind<'a> {
    Standard {
        obj: &'a ActiveObject,
        index: u32,
    },
    Media {
        texture: &'a MediaFrame,
        index: u32,
        blend_mode: BlendMode,
    },
    Raster {
        clip_instance: u64,
        index: u32,
        blend_mode: BlendMode,
    },
}

/// 押し出しのパイプライン。乗算済みアルファの色と、奥行きを同時に描く。
pub(super) fn build_extrude_pipeline(device: &ngpu::api::Device, source: &str) -> RenderPipeline {
    let over = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        op: BlendOp::Add,
    };
    let shader = create_shader(device, "Extrude", source);
    let target = |format, blend| ColorTargetState {
        format,
        blend,
        write_mask: ColorWrites::ALL,
    };
    device
        .create_render_pipeline(&RenderPipelineDesc {
            vertex: &shader,
            fragment: &shader,
            vertex_layout: VertexBufferLayout::empty(),
            topology: PrimitiveTopology::TriangleList,
            targets: &[
                target(
                    TextureFormat::Rgba16Float,
                    Some(BlendState {
                        color: over,
                        alpha: over,
                    }),
                ),
                target(TextureFormat::Rgba32Float, None),
            ],
            depth_stencil: Some(DepthStencilState {
                format: DepthFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
            }),
            sample_count: SampleCount::X1,
        })
        .expect(&t!("レンダーパイプライン生成失敗"))
}
