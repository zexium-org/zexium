struct Uniforms { float4 p[3]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float stroke_thickness = u.p[0].x;
    float opacity = u.p[0].y;
    float outline_only = u.p[0].w;
    float layout = u.p[1].x;
    float distance = u.p[1].y;
    float size = u.p[1].z;
    float strength = u.p[1].w;
    float color_r = u.p[2].x;
    float color_g = u.p[2].y;
    float color_b = u.p[2].z;
    float color_a = u.p[2].w;
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    if (u.step_info.x < 0.5)
    {
        // 直線の縁が距離 stroke_thickness になるのは、sigma = 太さ / 2 で閾値 Φ(-2)。
        float v = map_tex.Sample(input_sampler, in.uv).a;
        return float4(stroke_thickness > 0.0 ? saturate((v - 0.02275) / max(fwidth(v), 1e-5) + 0.5) : v);
    }
    float coverage = halftone(map_tex, input_sampler, in.uv * dims - center, center, max(distance, 0.1), size / 100.0, strength / 100.0, float4(color_r, color_g, color_b, 1.0) * color_a, int(layout)).a;
    float4 dots = float4(color_r, color_g, color_b, 1.0) * color_a * (coverage * opacity / 100.0);
    float4 c = input_tex.Sample(input_sampler, in.uv);
    return outline_only > 0.5 ? dots * (1.0 - c.a) : over(c, dots);
}
