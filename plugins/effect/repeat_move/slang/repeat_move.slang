struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float span = u.p[0].z;
    float easing_type = u.p[0].w;
    float easing_mode = u.p[1].x;
    float centering = u.p[1].y;
    float amount = repeat_rate(u.frame, span, int(easing_type), int(easing_mode), centering > 0.5);
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(x, y) * amount, float2(1.0, 1.0), 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
