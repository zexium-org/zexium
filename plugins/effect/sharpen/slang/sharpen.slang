struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float sharpness = u.p[0].x;
    float threshold = u.p[0].y;
    float2 texel = 1.0 / tex_dims(input_tex);
    float4 c = input_tex.Sample(input_sampler, in.uv);
    float4 blurred = float4(0.0);
    for (int i = 0; i < 9; i++)
    {
        int2 o = int2(i % 3 - 1, i / 3 - 1);
        float w = float((2 - abs(o.x)) * (2 - abs(o.y))) / 16.0;
        blurred += input_tex.SampleLevel(input_sampler, in.uv + float2(o) * texel, 0.0) * w;
    }
    float3 detail = c.rgb - blurred.rgb;
    float keep = dot(abs(detail), float3(1.0 / 3.0)) >= threshold / 100.0 ? 1.0 : 0.0;
    return float4(clamp(c.rgb + detail * sharpness * keep, float3(0.0), c.aaa), c.a);
}
