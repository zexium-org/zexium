struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float jump_height = u.p[0].x;
    float stretch = u.p[0].y;
    float period = u.p[0].z;
    float distortion = u.p[0].w;
    float interval = u.p[1].x;
    float x = u.p[1].y;
    float y = u.p[1].z;
    float reverse_in = u.p[1].w;
    float reverse_out = u.p[2].x;
    float is_in = u.p[2].y;
    float is_out = u.p[2].z;
    float seconds = u.p[2].w;
    float fps = max(u.frame.time.z, 1.0);
    float position = u.frame.time.x / fps;
    float total = u.frame.time.y / fps;
    float height = u.frame.bounds.w;
    float in_rate = is_in > 0.5 && seconds > 0.0 ? saturate(position / seconds) : 1.0;
    float out_rate = is_out > 0.5 && seconds > 0.0 ? saturate((total - position) / seconds) : 1.0;
    bool reversed = false;
    if (position < seconds && in_rate < out_rate) reversed = reverse_in > 0.5;
    else if (total - seconds < position && out_rate < in_rate) reversed = reverse_out > 0.5;
    float4 motion = jump_motion(seconds * (1.0 - min(in_rate, out_rate)), seconds, period, interval, jump_height,
                                height * stretch / 100.0, height / 2.0 * distortion / 100.0, float2(x, y), height, true);
    float2 scale = float2(reversed ? -motion.z : motion.z, motion.w);
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, motion.xy, scale, 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
