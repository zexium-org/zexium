//! ngpuパイプライン生成（段5 sliceB）。
//!
//! wgpu版（Slangモジュール生成・BindGroupLayout前提のパイプライン）は
//! 削除した。内蔵シェーダはngpu形式のSlangを直接埋め込み、
//! `bindlessスロットは宣言名でマージされる（bind_layouts参照`）。
//!
//! ABI v2: オブジェクトプラグインが公開するSlangがあればそれを使い、
//! 無ければ内蔵shapeシェーダで描画する。エフェクトはdraw.rs参照。

use super::{
    ActiveObject, ComputePipeline, HashMap, RenderPipeline, RenderPipeline2, Texture, registry,
};
use ngpu::api::device::Device;
use ngpu::api::pipeline::{
    AnySignature, Blend, BlendComponent, BlendFactor, BlendOp, BlendState, ColorTargetState,
    ColorWrites, ComputePipelineDesc, DepthStencilState, DepthWrite, PrimitiveTopology,
    RenderPipelineDesc, SampleCount, VertexBufferLayout,
};
use ngpu::api::resource::{CompareFunction, DepthFormat, RenderFormat};
use ngpu::api::shader::{
    ComputeStage, FragmentStage, ShaderDesc, ShaderModule, ShaderStage, VertexStage,
};
use zexium_foundation::components::BlendMode;

mod sources;

use sources::{CLIP_COMPOSITE_SLANG, COMPOSITE_SLANG, MEDIA_SLANG, READBACK_SLANG, STANDARD_SLANG};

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

fn blend_variants<T>(
    build: impl Fn(BlendState) -> Result<T, String>,
) -> Result<[T; BLEND_VARIANT_COUNT], String> {
    let variants: [Result<T, String>; BLEND_VARIANT_COUNT] = std::array::from_fn(|i| {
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
        build(blend_state_for(mode))
    });
    let variants = variants.into_iter().collect::<Result<Vec<_>, _>>()?;
    variants
        .try_into()
        .map_err(|_| "ブレンドの種類数が一致しません".to_owned())
}

fn create_shader<'d, S: ShaderStage>(
    device: &Device<'d>,
    label: &str,
    source: &str,
) -> Result<ShaderModule<'d, S>, String> {
    device
        .create_shader_as::<S>(&ShaderDesc {
            label: Some(label),
            source,
            gpu_types: &[],
        })
        .map_err(|err| {
            t!(
                "[Zexium] シェーダ生成失敗: %{arg0}",
                arg0 = format!("{label}: {err}")
            )
        })
}

fn build_render_pipeline<'d>(
    device: &Device<'d>,
    label: &str,
    vertex: &ShaderModule<'d, VertexStage>,
    fragment: &ShaderModule<'d, FragmentStage>,
    blend: Option<BlendState>,
    depth_write: bool,
) -> Result<RenderPipeline<'d>, String> {
    device
        .create_render_pipeline::<AnySignature, 1>(
            None,
            &RenderPipelineDesc {
                label: Some(label),
                vertex,
                fragment,
                vertex_layout: VertexBufferLayout::empty(),
                topology: PrimitiveTopology::TriangleList,
                targets: [ColorTargetState {
                    format: RenderFormat::Rgba16Float,
                    blend: blend.map_or(Blend::Replace, Blend::State),
                    write_mask: ColorWrites::ALL,
                }],
                depth_stencil: Some(DepthStencilState {
                    format: DepthFormat::Depth32Float,
                    depth_write: if depth_write {
                        DepthWrite::Enabled
                    } else {
                        DepthWrite::Disabled
                    },
                    depth_compare: CompareFunction::LessEqual,
                }),
                sample_count: SampleCount::X1,
            },
        )
        .map_err(|error| format!("{}: {error}", t!("レンダーパイプライン生成失敗")))
}

fn build_blend_pipelines<'d>(
    device: &Device<'d>,
    label: &str,
    source: &str,
    depth_write: bool,
) -> Result<[RenderPipeline<'d>; BLEND_VARIANT_COUNT], String> {
    let vertex = create_shader::<VertexStage>(device, label, source)?;
    let fragment = create_shader::<FragmentStage>(device, label, source)?;
    blend_variants(|blend| {
        build_render_pipeline(device, label, &vertex, &fragment, Some(blend), depth_write)
    })
}

/// 標準オブジェクト（shape）パイプライン。プラグインSlangの代替として
/// 内蔵shapeシェーダを使う。頂点数はプラグイン申告値を保持する。
pub(super) fn build_standard_pipelines<'d>(
    device: &Device<'d>,
) -> Result<HashMap<u32, ([RenderPipeline<'d>; BLEND_VARIANT_COUNT], u32)>, String> {
    let fallback = build_blend_pipelines(device, "Standard Object", STANDARD_SLANG, true)?;
    Ok(registry()
        .iter()
        .filter_map(|plugin| {
            let vertex_count = unsafe { (plugin.vtable.vertex_count)() };
            if vertex_count == 0 {
                return None;
            }
            // ABI v2: プラグイン公開Slangがあればそれをコンパイルする。
            let slang = unsafe { (plugin.vtable.slang)() };
            let slang = unsafe { slang.as_slice() };
            // プラグインの Slang が使えなければ、内蔵の図形で描く。
            let pipelines = if slang.is_empty() {
                fallback.clone()
            } else {
                let source = String::from_utf8_lossy(slang).into_owned();
                let wrapped = super::plugin_effect::wrap_object_slang(&source);
                build_blend_pipelines(device, &plugin.stable_id, &wrapped, true).unwrap_or_else(
                    |error| {
                        eprintln!("{error}");
                        fallback.clone()
                    },
                )
            };
            Some((plugin.kind_id, (pipelines, vertex_count)))
        })
        .collect())
}

pub(super) fn build_media_pipelines<'d>(
    device: &Device<'d>,
) -> Result<[RenderPipeline<'d>; BLEND_VARIANT_COUNT], String> {
    build_blend_pipelines(device, "Media Object", MEDIA_SLANG, false)
}

pub(super) fn build_composite_pipelines<'d>(
    device: &Device<'d>,
) -> Result<[RenderPipeline<'d>; BLEND_VARIANT_COUNT], String> {
    build_blend_pipelines(device, "Composite", COMPOSITE_SLANG, true)
}

pub(super) fn build_clip_composite_pipelines<'d>(
    device: &Device<'d>,
) -> Result<[RenderPipeline<'d>; BLEND_VARIANT_COUNT], String> {
    build_blend_pipelines(device, "Clip Composite", CLIP_COMPOSITE_SLANG, true)
}

pub(super) fn build_readback_pipeline<'d>(
    device: &Device<'d>,
) -> Result<ComputePipeline<'d>, String> {
    let shader = create_shader::<ComputeStage>(device, "Texture Readback", READBACK_SLANG)?;
    device
        .create_compute_pipeline::<AnySignature, _>(
            (),
            None,
            &ComputePipelineDesc {
                label: Some("Texture Readback"),
                shader: &shader,
            },
        )
        .map_err(|error| format!("{}: {error}", t!("computeパイプライン生成失敗")))
}

pub(super) enum EffectObjectDrawKind<'d, 'a> {
    Standard {
        obj: &'a ActiveObject,
        index: u32,
    },
    Media {
        texture: &'a Texture<'d>,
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
pub(super) fn build_extrude_pipeline<'d>(
    device: &Device<'d>,
    source: &str,
) -> Result<RenderPipeline2<'d>, String> {
    let over = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        op: BlendOp::Add,
    };
    let vertex = create_shader::<VertexStage>(device, "Extrude", source)?;
    let fragment = create_shader::<FragmentStage>(device, "Extrude", source)?;
    let target = |format, blend| ColorTargetState {
        format,
        blend,
        write_mask: ColorWrites::ALL,
    };
    device
        .create_render_pipeline::<AnySignature, 2>(
            None,
            &RenderPipelineDesc {
                label: Some("Extrude"),
                vertex: &vertex,
                fragment: &fragment,
                vertex_layout: VertexBufferLayout::empty(),
                topology: PrimitiveTopology::TriangleList,
                targets: [
                    target(
                        RenderFormat::Rgba16Float,
                        Blend::State(BlendState {
                            color: over,
                            alpha: over,
                        }),
                    ),
                    target(RenderFormat::R32Float, Blend::Replace),
                ],
                depth_stencil: Some(DepthStencilState {
                    format: DepthFormat::Depth32Float,
                    depth_write: DepthWrite::Enabled,
                    depth_compare: CompareFunction::LessEqual,
                }),
                sample_count: SampleCount::X1,
            },
        )
        .map_err(|error| format!("{}: {error}", t!("レンダーパイプライン生成失敗")))
}
