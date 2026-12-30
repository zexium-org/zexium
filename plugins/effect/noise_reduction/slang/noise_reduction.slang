struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float strength = u.p[0].x;
    float range = u.p[0].y;
    float threshold = u.p[0].z;
    float2 texel = 1.0 / tex_dims(input_tex);
    float4 c = input_tex.SampleLevel(input_sampler, in.uv, 0.0);
    if (c.a < 0.001) return c;
    int r = int(round(range));
    float limit = threshold / 512.0;
    float3 sum = float3(0.0);
    for (int y = -r; y <= r; y++)
    {
        for (int x = -r; x <= r; x++)
        {
            float4 s = input_tex.SampleLevel(input_sampler, in.uv + float2(x, y) * texel, 0.0);
            float3 d = s.rgb - c.rgb;
            float3 excess = max((abs(d) - limit) * 2.0, float3(0.0));
            float3 w = min(float3(min(c.a, s.a)), max(abs(d) - excess, float3(0.0)));
            sum += sign(d) * w;
        }
    }
    float side = float(2 * r + 1);
    float3 rgb = c.rgb + sum * (strength / 100.0 / (side * side));
    return float4(min(max(c.rgb, c.aaa), max(rgb, float3(0.0))), c.a);
}
