//! 組み込みの Slang。

pub(super) const STANDARD_SLANG: &str = r"
import ngpu_std;

struct Uniforms {
    float4x4 mvp;
    float opacity;
    float sides;
    float extrude_depth;
    float figure;
    float4 fill_color;
    float4 extra[8];
};

struct VertexOutput {
    float4 position : SV_Position;
    float4 color : COLOR0;
};

static const uint MAX_SIDES = 32u;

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

pub(super) const MEDIA_SLANG: &str = r"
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

/// 合成シェーダの共通部分。画面全体の三角形と、色と深度の出力。
///
/// オブジェクトが深度を書いた画素はその値、他の画素は置いた面の深度で合成する。
/// 見えない画素は捨て、後のオブジェクトを隠さない。面の深度は、同じ面の図形と丸め誤差で
/// 前後しないように、わずかに手前へ寄せる。
macro_rules! composite_shader {
    ($body:literal) => {
        concat!(
            r"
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

struct Composited {
    float4 color : SV_Target;
    float depth : SV_Depth;
};

Composited composited(float4 color, BufRO<float> pixels, uint stride, float3 plane,
                      VertexOutput input) {
    if (color.a <= 1.0 / 255.0) {
        discard;
    }
    Composited result;
    result.color = color;
    float written = 1.0;
    if (stride != 0u) {
        written = pixels[uint(input.position.y) * stride + uint(input.position.x)];
    }
    float2 ndc = input.uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    result.depth = written < 1.0 ? written : saturate(dot(plane, float3(ndc, 1.0)) - 2e-6);
    return result;
}
",
            $body
        )
    };
}

pub(super) const COMPOSITE_SLANG: &str = composite_shader!(
    r"
[ngpu_fragment]
Composited fs_main(Interpolated<float4> src_tex, Filter src_sampler, BufRO<float> pixels,
                   uint stride, float plane_x, float plane_y, float plane_w,
                   VertexOutput input) {
    return composited(src_tex.Sample(src_sampler, input.uv), pixels, stride,
                      float3(plane_x, plane_y, plane_w), input);
}
"
);

pub(super) const CLIP_COMPOSITE_SLANG: &str = composite_shader!(
    r"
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
Composited fs_main(Interpolated<float4> content_tex, Interpolated<float4> mold_tex,
                   Filter clip_sampler, BufRO<float> pixels, uint mode, float chroma_hue,
                   float chroma_tolerance, uint blend_edge, uint stride, float plane_x,
                   float plane_y, float plane_w, VertexOutput input) {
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
    return composited(float4(content.rgb, content.a * mask), pixels, stride,
                      float3(plane_x, plane_y, plane_w), input);
}
"
);

pub(super) const READBACK_SLANG: &str = r"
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
