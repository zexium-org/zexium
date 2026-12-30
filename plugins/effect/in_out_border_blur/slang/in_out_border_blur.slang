struct Uniforms { float4 p[2]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);

    float4 c = input_tex.Sample(input_sampler, in.uv);
    return u.step_info.y > 0.0 ? c * saturate(2.0 * map_tex.Sample(input_sampler, in.uv).a - 1.0) : c;
}
