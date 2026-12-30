struct Uniforms { float4 p[4]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float opacity = u.p[0].z;
    float angle = u.p[0].w;
    float layout = u.p[1].y;
    float distance = u.p[1].z;
    float size = u.p[1].w;
    float strength = u.p[2].x;
    float color_r = u.p[2].y;
    float color_g = u.p[2].z;
    float color_b = u.p[2].w;
    float color_a = u.p[3].x;
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    if (u.step_info.x < 0.5) return float4(input_tex.Sample(input_sampler, in.uv).a);
    // 網点にした影を回転・移動する（格子は影と共に動く）。
    float c_ = cos(radians(angle));
    float s_ = sin(radians(angle));
    float2 p = in.uv * dims - center - float2(x, y);
    float2 from = float2(p.x * c_ + p.y * s_, p.y * c_ - p.x * s_);
    float4 dots = halftone(map_tex, input_sampler, from, center, max(distance, 0.1), size / 100.0, strength / 100.0, float4(color_r, color_g, color_b, 1.0) * color_a, int(layout));
    return over(input_tex.Sample(input_sampler, in.uv), dots * (opacity / 100.0));
}
