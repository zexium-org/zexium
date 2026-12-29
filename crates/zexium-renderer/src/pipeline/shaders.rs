//! ngpuパイプライン生成（段5 sliceB）。
//!
//! wgpu版（Slangモジュール生成・BindGroupLayout前提のパイプライン）は
//! 削除した。内蔵シェーダはngpu形式のSlangを直接埋め込み、
//! bindlessスロットは宣言名でマージされる（bind_layouts参照）。
//!
//! ABI v2: オブジェクトプラグインが公開するSlangがあればそれを使い、
//! 無ければ内蔵shapeシェーダで描画する。エフェクトはdraw.rs参照。

use super::*;
use ngpu::api::{
    BlendComponent, BlendFactor, BlendOp, BlendState, ColorTargetState, ColorWrites,
    CompareFunction, ComputePipeline, ComputePipelineDesc, DepthFormat, DepthStencilState,
    PrimitiveTopology, RenderPipeline, RenderPipelineDesc, SampleCount, ShaderDesc, ShaderModule,
    TextureFormat, VertexBufferLayout,
};
use zexium_ecs::components::BlendMode;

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

const STANDARD_SLANG: &str = r"
import ngpu_std;

struct Uniforms {
    float4x4 mvp;
    float opacity;
    float sides;
    float extrude_depth;
    float _pad0;
    float4 fill_color;
};

struct VertexOutput {
    float4 position : SV_Position;
    float4 color : COLOR0;
};

static const uint MAX_SIDES = 32u;
static const float PI = 3.14159265358979;

[ngpu_vertex]
VertexOutput vs_main(BufRO<Uniforms> uniforms, uint index, VertexId vertex_id) {
    Uniforms u = uniforms[index];
    uint tri = vertex_id.value / 3u;
    uint corner = vertex_id.value % 3u;
    bool front = tri < MAX_SIDES;
    uint local_tri = front ? tri : tri - MAX_SIDES;
    uint sides_u = max(uint(u.sides), 3u);
    bool visible = local_tri < sides_u;
    float3 pos = float3(0.0, 0.0, 0.0);
    if (visible) {
        if (corner == 1u) {
            float a = (float(local_tri) / float(sides_u)) * 2.0 * PI;
            pos = float3(cos(a) * 0.5, sin(a) * 0.5, 0.0);
        } else if (corner == 2u) {
            float a = (float(local_tri + 1u) / float(sides_u)) * 2.0 * PI;
            pos = float3(cos(a) * 0.5, sin(a) * 0.5, 0.0);
        }
    }
    if (!front) {
        pos.z = -u.extrude_depth;
    }
    VertexOutput out;
    out.position = mul(u.mvp, float4(pos, 1.0));
    out.color = float4(u.fill_color.rgb, u.fill_color.a * u.opacity);
    return out;
}

[ngpu_fragment]
float4 fs_main(VertexOutput input) : SV_Target {
    return input.color;
}
";

const MEDIA_SLANG: &str = r"
import ngpu_std;

struct Uniforms {
    float4x4 mvp;
    float opacity;
    uint color_matrix;
    uint color_range;
    float _pad0;
};

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
    float opacity : TEXCOORD1;
};

[ngpu_vertex]
VertexOutput vs_main(BufRO<Uniforms> uniforms, uint index, VertexId vertex_id) {
    Uniforms u = uniforms[index];
    float2 positions[6] = {
        float2(-0.5, -0.5), float2(0.5, -0.5), float2(0.5, 0.5),
        float2(-0.5, -0.5), float2(0.5, 0.5), float2(-0.5, 0.5),
    };
    float2 uvs[6] = {
        float2(0.0, 1.0), float2(1.0, 1.0), float2(1.0, 0.0),
        float2(0.0, 1.0), float2(1.0, 0.0), float2(0.0, 0.0),
    };
    VertexOutput out;
    out.position = mul(u.mvp, float4(positions[vertex_id.value], 0.0, 1.0));
    out.uv = uvs[vertex_id.value];
    out.opacity = u.opacity;
    return out;
}

[ngpu_fragment]
float4 fs_main(Interpolated<float4> media_texture, Filter media_sampler,
               VertexOutput input) : SV_Target {
    float4 sampled = media_texture.Sample(media_sampler, input.uv);
    float alpha = sampled.a * input.opacity;
    if (alpha <= 0.0001) {
        discard;
    }
    return float4(sampled.rgb, alpha);
}
";

const VIDEO_SLANG: &str = r"
import ngpu_std;

struct Uniforms {
    float4x4 mvp;
    float opacity;
    uint color_matrix;
    uint color_range;
    float _pad0;
};

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
    float opacity : TEXCOORD1;
    float color_matrix : TEXCOORD2;
    float color_range : TEXCOORD3;
};

[ngpu_vertex]
VertexOutput vs_main(BufRO<Uniforms> uniforms, uint index, VertexId vertex_id) {
    Uniforms u = uniforms[index];
    float2 positions[6] = {
        float2(-0.5, -0.5), float2(0.5, -0.5), float2(0.5, 0.5),
        float2(-0.5, -0.5), float2(0.5, 0.5), float2(-0.5, 0.5),
    };
    float2 uvs[6] = {
        float2(0.0, 1.0), float2(1.0, 1.0), float2(1.0, 0.0),
        float2(0.0, 1.0), float2(1.0, 0.0), float2(0.0, 0.0),
    };
    VertexOutput out;
    out.position = mul(u.mvp, float4(positions[vertex_id.value], 0.0, 1.0));
    out.uv = uvs[vertex_id.value];
    out.opacity = u.opacity;
    out.color_matrix = float(u.color_matrix);
    out.color_range = float(u.color_range);
    return out;
}

float3 yuv_to_rgb(float y, float u, float v, uint color_matrix) {
    float kr, kb;
    if (color_matrix == 0u) {
        kr = 0.299; kb = 0.114;
    } else if (color_matrix == 2u) {
        kr = 0.2627; kb = 0.0593;
    } else {
        kr = 0.2126; kb = 0.0722;
    }
    float kg = 1.0 - kr - kb;
    float r = y + 2.0 * (1.0 - kr) * v;
    float b = y + 2.0 * (1.0 - kb) * u;
    float g = (y - kr * r - kb * b) / kg;
    return float3(r, g, b);
}

[ngpu_fragment]
float4 fs_main(Interpolated<float4> plane_y, Interpolated<float4> plane_uv,
               Filter media_sampler, VertexOutput input) : SV_Target {
    float y_raw = plane_y.Sample(media_sampler, input.uv).r;
    float2 uv_raw = plane_uv.Sample(media_sampler, input.uv).rg;
    float y;
    float u;
    float v;
    if (uint(input.color_range + 0.5) == 1u) {
        y = y_raw;
        u = uv_raw.x - 0.5;
        v = uv_raw.y - 0.5;
    } else {
        y = (y_raw - 16.0 / 255.0) * (255.0 / 219.0);
        u = (uv_raw.x - 16.0 / 255.0) * (255.0 / 224.0) - 0.5;
        v = (uv_raw.y - 16.0 / 255.0) * (255.0 / 224.0) - 0.5;
    }
    float3 rgb = yuv_to_rgb(y, u, v, uint(input.color_matrix + 0.5));
    return float4(clamp(rgb, float3(0.0, 0.0, 0.0), float3(1.0, 1.0, 1.0)),
                  input.opacity);
}
";

const COMPOSITE_SLANG: &str = concat!(
    "import ngpu_std;\n",
    r"
struct VertexOutput {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

[ngpu_vertex]
VertexOutput vs_main(VertexId vertex_id) {
    float2 uv = float2(float((vertex_id.value << 1u) & 2u),
                       float(vertex_id.value & 2u));
    VertexOutput out;
    out.position = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

[ngpu_fragment]
float4 fs_main(Interpolated<float4> src_tex, Filter src_sampler,
               VertexOutput input) : SV_Target {
    return src_tex.Sample(src_sampler, input.uv);
}
"
);

const CLIP_COMPOSITE_SLANG: &str = r"
import ngpu_std;

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

[ngpu_vertex]
VertexOutput vs_main(VertexId vertex_id) {
    float2 uv = float2(float((vertex_id.value << 1u) & 2u),
                       float(vertex_id.value & 2u));
    VertexOutput out;
    out.position = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

float rgb_to_hue(float3 c) {
    float mx = max(c.r, max(c.g, c.b));
    float mn = min(c.r, min(c.g, c.b));
    float delta = mx - mn;
    if (delta == 0.0) {
        return 0.0;
    }
    if (mx == c.r) {
        return 60.0 * fmod((c.g - c.b) / delta, 6.0);
    }
    if (mx == c.g) {
        return 60.0 * ((c.b - c.r) / delta + 2.0);
    }
    return 60.0 * ((c.r - c.g) / delta + 4.0);
}

float hue_distance(float a, float b) {
    float d = fmod(fmod(a - b, 360.0) + 360.0, 360.0);
    return min(d, 360.0 - d);
}

[ngpu_fragment]
float4 fs_main(Interpolated<float4> content_tex, Interpolated<float4> mold_tex,
               Filter clip_sampler, uint mode, float chroma_hue,
               float chroma_tolerance, uint blend_edge,
               VertexOutput input) : SV_Target {
    float4 content = content_tex.Sample(clip_sampler, input.uv);
    float4 mold = mold_tex.Sample(clip_sampler, input.uv);
    float mask;
    if (mode == 0u) {
        mask = mold.a;
    } else if (mode == 1u) {
        mask = 1.0 - mold.a;
    } else if (mode == 2u) {
        mask = dot(mold.rgb, float3(0.2126, 0.7152, 0.0722));
    } else if (mode == 3u) {
        mask = 1.0 - dot(mold.rgb, float3(0.2126, 0.7152, 0.0722));
    } else {
        float d = hue_distance(rgb_to_hue(mold.rgb), chroma_hue);
        mask = d > chroma_tolerance ? 1.0 : 0.0;
    }
    if (blend_edge == 0u) {
        mask = mask > 0.5 ? 1.0 : 0.0;
    }
    return float4(content.rgb, content.a * mask);
}
";

const REDUCE_MEAN_SLANG: &str = r"
import ngpu_std;

static const float SCALE = 1000000.0;

[ngpu_compute]
[numthreads(8, 8, 1)]
void cs_main(Interpolated<float4> src_tex, Scattered<Interlocked<uint>> acc,
             uint width, uint height, ThreadId id) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    float4 c = src_tex.Load(int3(int(id.x), int(id.y), 0));
    InterlockedAdd(acc[0], uint(clamp(c.r, 0.0, 1.0) * SCALE));
    InterlockedAdd(acc[1], uint(clamp(c.g, 0.0, 1.0) * SCALE));
    InterlockedAdd(acc[2], uint(clamp(c.b, 0.0, 1.0) * SCALE));
    InterlockedAdd(acc[3], uint(clamp(c.a, 0.0, 1.0) * SCALE));
    InterlockedAdd(acc[4], 1u);
}
";

const READBACK_SLANG: &str = r"
import ngpu_std;

[ngpu_compute]
[numthreads(8, 8, 1)]
void cs_main(Interpolated<float4> src, Scattered<float4> dst,
             uint width, uint height, ThreadId id) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    dst[id.y * width + id.x] = src.Load(int3(int(id.x), int(id.y), 0));
}
";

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

pub(super) fn build_clip_composite_pipeline(device: &ngpu::api::Device) -> RenderPipeline {
    let shader = create_shader(device, "Clip Composite", CLIP_COMPOSITE_SLANG);
    build_render_pipeline(device, &shader, Some(BlendState::ALPHA), false)
}

pub(super) fn build_reduce_mean_pipeline(device: &ngpu::api::Device) -> ComputePipeline {
    let shader = create_shader(device, "Reduce Mean", REDUCE_MEAN_SLANG);
    device
        .create_compute_pipeline(&ComputePipelineDesc {
            label: Some("Reduce Mean"),
            shader: &shader,
        })
        .expect(&t!("computeパイプライン生成失敗"))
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
    Text {
        clip_instance: u64,
        index: u32,
        blend_mode: BlendMode,
    },
}
