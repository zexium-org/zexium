struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float radius = u.p[0].x;
    float angle = u.p[0].y;
    float sync_rotation = u.p[0].z;
    float2 dims = tex_dims(input_tex);
    float2 from = transform_source(u.frame, in.uv, dims, radius * float2(cos(radians(angle)), sin(radians(angle))), float2(1.0, 1.0), sync_rotation > 0.5 ? angle + 90.0 : 0.0, float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, from) * inside(from);
}
