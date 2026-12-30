struct Uniforms { float4 p[1]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float strength = u.p[0].x;
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);

    float4 c = input_tex.Sample(input_sampler, in.uv);
    float4 glow = map_tex.Sample(input_sampler, in.uv);
    float s = saturate(strength / 100.0);
    float4 lit = float4(max(glow.rgb, c.rgb * glow.a), glow.a);
    return c * (1.0 - glow.a * s) + lit * s;
}
