struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float opacity = u.p[0].x;
    float span = u.p[0].y;
    float easing_type = u.p[0].z;
    float easing_mode = u.p[0].w;
    float amount = repeat_rate(u.frame, span, int(easing_type), int(easing_mode), false);
    return input_tex.Sample(input_sampler, in.uv) * lerp(1.0, opacity / 100.0, amount);
}
