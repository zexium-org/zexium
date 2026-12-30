struct Uniforms { float4 p[4]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float thickness = u.p[0].x;
    float blur = u.p[0].y;
    float x = u.p[0].z;
    float y = u.p[0].w;
    float opacity = u.p[1].x;
    float zoom = u.p[1].y;
    float angle = u.p[1].z;
    float outline_only = u.p[1].w;
    float angular = u.p[2].x;
    float color_r = u.p[2].y;
    float color_g = u.p[2].z;
    float color_b = u.p[2].w;
    float color_a = u.p[3].x;
    float smoothness = u.p[3].y;
    if (u.step_info.x < 0.0)
        return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    int step_index = int(u.step_info.x);
    if (step_index == 0)
    {
        float2 offset = u.step_info.yz / tex_dims(input_tex);
        float4 result = input_tex.Sample(input_sampler, in.uv);
        if (inside(in.uv - offset) > 0.0) result = max(result, input_tex.Sample(input_sampler, in.uv - offset));
        if (inside(in.uv + offset) > 0.0) result = max(result, input_tex.Sample(input_sampler, in.uv + offset));
        return result;
    }
    if (step_index == 1)
    {
        float cover = input_tex.Sample(input_sampler, in.uv).a;
        // Φ(-2) を閾値とし、画素幅で境界を平滑化する。
        if (u.step_info.y > 0.5) cover = saturate((cover - 0.02275) / max(fwidth(cover), 1e-5) + 0.5);
        float softness = smoothness / 100.0;
        if (softness <= 0.0) cover = cover >= 0.5 ? 1.0 : 0.0;
        else cover = smoothstep(0.0, 1.0, saturate((cover - (0.5 - softness * 0.5)) / softness));
        return float4(float3(color_r, color_g, color_b) * color_a, color_a) * cover;
    }
    bool moved = x != 0.0 || y != 0.0 || zoom != 100.0 || angle != 0.0;
    float2 at = transform_source(u.frame, in.uv, tex_dims(input_tex), float2(x, y), float2(zoom, zoom) / 100.0, angle,
                                 float2(0.0, 0.0), float2(0.0, 0.0));
    float4 edge = input_tex.Sample(input_sampler, at) * (inside(at) * opacity / 100.0);
    // 縁のみ、または縁を動かす場合は、元の形を抜いた輪にする。
    if (outline_only > 0.5 || moved) edge *= 1.0 - map_tex.Sample(map_sampler, at).a * inside(at);
    if (outline_only > 0.5) return edge;
    float4 original = map_tex.Sample(map_sampler, in.uv);
    return moved ? over(edge, original) : over(original, edge);
}
