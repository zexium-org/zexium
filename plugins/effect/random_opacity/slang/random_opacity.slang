struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float opacity = u.p[0].x;
    float span = u.p[0].y;
    float amount = saturate((100.0 + (opacity - 100.0) * random_rate(u.frame, span, 0u)) / 100.0);
    return input_tex.Sample(input_sampler, in.uv) * amount;
}
