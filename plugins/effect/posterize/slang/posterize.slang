struct Uniforms { float4 p[1]; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;
// 乗算済みアルファを解除する。
float4 straight(float4 c)
{
    return c.a > 0.0 ? float4(c.rgb / c.a, c.a) : float4(0.0, 0.0, 0.0, 0.0);
}

float4 premultiplied(float4 c)
{
    float a = saturate(c.a);
    return float4(saturate(c.rgb) * a, a);
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 c = straight(input_tex.Sample(input_sampler, in.uv));
    float3 levels = max(floor(u.p[0].xyz), float3(2.0, 2.0, 2.0));
    float3 step_index = min(floor(c.rgb * levels), levels - 1.0);
    return premultiplied(float4(step_index / (levels - 1.0), c.a));
}
