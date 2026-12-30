struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float rate = in_out_rate(u.frame, u.p[0].y > 0.5, u.p[0].z > 0.5, u.p[0].w);
    float opacity = lerp(u.p[0].x / 100.0, 1.0, ease(int(u.p[1].x), int(u.p[1].y), rate));
    return input_tex.Sample(input_sampler, in.uv) * opacity;
}
