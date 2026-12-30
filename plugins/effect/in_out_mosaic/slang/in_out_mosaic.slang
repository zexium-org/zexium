struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float value = u.p[0].x;
    float is_in = u.p[0].y;
    float is_out = u.p[0].z;
    float seconds = u.p[0].w;
    float easing_type = u.p[1].x;
    float easing_mode = u.p[1].y;
    float amount = ease(int(easing_type), int(easing_mode), in_out_rate(u.frame, is_in > 0.5, is_out > 0.5, seconds));
    float2 dims = tex_dims(input_tex);
    float cell = max(1.0, lerp(value, 1.0, amount));
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    float2 position = cell <= 1.0 ? p : (floor(p / cell) + 0.5) * cell;
    return input_tex.Sample(input_sampler, (position + center) / dims);
}
