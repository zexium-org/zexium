struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float angle_x = u.p[0].x;
    float angle_y = u.p[0].y;
    float center_point = u.p[0].z;
    float center_x = u.p[0].w;
    float center_y = u.p[1].x;
    float span = u.p[1].y;
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(0.0, 0.0), float2(1.0, 1.0), 0.0,
                                     float2(angle_x * (random_rate(u.frame, span, 0u) - 0.5), angle_y * (random_rate(u.frame, span, 1u) - 0.5)), skew_pivot(u.frame, int(center_point), float2(center_x, center_y)));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
