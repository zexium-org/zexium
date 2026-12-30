struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float2 dims = tex_dims(input_tex);
    float2 from = transform_source(u.frame, in.uv, dims, float2(x, y), float2(1.0, 1.0), 0.0, float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, from) * inside(from);
}
