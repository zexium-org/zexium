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
    // Direct2D の式は非公開のため、輝度で重み付けした露出補正で近似する。
    float luma = dot(c.rgb, float3(0.2126, 0.7152, 0.0722));
    float highlight_weight = smoothstep(0.5, 1.0, luma);
    float shadow_weight = 1.0 - smoothstep(0.0, 0.5, luma);
    float stops = u.p[0].x / 100.0 * highlight_weight + u.p[0].y / 100.0 * shadow_weight;
    return premultiplied(float4(c.rgb * exp2(stops), c.a));
}
