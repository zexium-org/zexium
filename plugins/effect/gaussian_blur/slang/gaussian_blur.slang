struct Uniforms { float4 p[1]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float blur = u.p[0].x;
    float hard_border = u.p[0].y;
    if (u.step_info.x < 0.0)
        return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    return input_tex.Sample(input_sampler, in.uv);
}
