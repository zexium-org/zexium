struct Uniforms { float4 p[2]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float value = u.p[0].x;
    float is_in = u.p[0].y;
    float is_out = u.p[0].z;
    float seconds = u.p[0].w;
    float easing_type = u.p[1].x;
    float easing_mode = u.p[1].y;
    if (u.step_info.x < 0.0)
        return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    return input_tex.Sample(input_sampler, in.uv);
}
