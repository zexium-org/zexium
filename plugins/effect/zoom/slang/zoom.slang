struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float zoom = u.p[0].x;
    float zoom_x = u.p[0].y;
    float zoom_y = u.p[0].z;
    float nearest = u.p[0].w;
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(0.0, 0.0), float2(zoom_x, zoom_y) * zoom / 10000.0, 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    float2 sampled = nearest > 0.5 ? (floor(source * dims) + 0.5) / dims : source;
    return input_tex.Sample(input_sampler, sampled) * inside(source);
}
