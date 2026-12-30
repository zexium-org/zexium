struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float count = u.p[0].x;
    float range = u.p[0].y;
    float rotation = u.p[0].z;
    float random_move = u.p[0].w;
    float random_rotation = u.p[1].x;
    float random_seed = u.p[1].y;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    float seconds = u.frame.time.x / max(u.frame.time.z, 1.0);
    int total = int(clamp(count, 1.0, 512.0));
    uint seed = uint(u.frame.time.w) + uint(random_seed);
    float4 result = float4(0.0);
    for (int i = 0; i < total; i++)
    {
        float r[6];
        for (int k = 0; k < 6; k++) r[k] = random_unit(seed, uint(i), k) * 2.0 - 1.0;
        float2 place = float2(r[0], r[1]) * range * 0.5 + float2(r[2], r[3]) * random_move * seconds;
        float a = radians(r[4] * rotation * 0.5 + r[5] * random_rotation * seconds);
        float c = cos(a);
        float s = sin(a);
        float2 q = p - place;
        float2 from = (float2(q.x * c + q.y * s, q.y * c - q.x * s) + center) / dims;
        if (inside(from) > 0.0) result = over(input_tex.SampleLevel(input_sampler, from, 0.0), result);
    }
    return result;
}
