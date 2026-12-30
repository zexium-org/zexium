struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float span = u.p[0].z;
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(x * (random_rate(u.frame, span, 0u) - 0.5), y * (random_rate(u.frame, span, 1u) - 0.5)), float2(1.0, 1.0), 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
