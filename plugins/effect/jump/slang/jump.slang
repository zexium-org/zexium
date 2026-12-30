struct Uniforms { float4 p[2]; EffectFrame frame; };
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
    float fps = max(u.frame.time.z, 1.0);
    float height = u.frame.bounds.w;
    float4 motion = jump_motion(u.frame.time.x / fps, u.frame.time.y / fps, period, interval, jump_height,
                                height * stretch / 100.0, height / 2.0 * distortion / 100.0, float2(x, y), height, false);
    float2 dims = tex_dims(input_tex);
    float2 source = transform_source(u.frame, in.uv, dims, motion.xy, motion.zw, 0.0,
                                     float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, source) * (inside(source) * (1.0));
}
