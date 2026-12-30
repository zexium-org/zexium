struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float zoom = u.p[0].x;
    float zoom_x = u.p[0].y;
    float zoom_y = u.p[0].z;
    float is_in = u.p[0].w;
    float is_out = u.p[1].x;
    float seconds = u.p[1].y;
    float easing_type = u.p[1].z;
    float easing_mode = u.p[1].w;
    float amount = ease(int(easing_type), int(easing_mode), in_out_rate(u.frame, is_in > 0.5, is_out > 0.5, seconds));
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, float2(0.0, 0.0), lerp(float2(zoom_x, zoom_y) / 100.0, float2(1.0, 1.0), amount) * lerp(zoom / 100.0, 1.0, amount), 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
