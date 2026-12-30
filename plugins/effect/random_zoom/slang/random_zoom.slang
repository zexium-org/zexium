struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float zoom = u.p[0].x;
    float zoom_x = u.p[0].y;
    float zoom_y = u.p[0].z;
    float span = u.p[0].w;
    float uniform_scale = (100.0 + (zoom - 100.0) * random_rate(u.frame, span, 0u)) / 100.0;
    float2 axis_scale = float2(100.0 + (zoom_x - 100.0) * random_rate(u.frame, span, 1u),
                               100.0 + (zoom_y - 100.0) * random_rate(u.frame, span, 2u)) / 100.0;
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(0.0, 0.0), axis_scale * uniform_scale, 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
