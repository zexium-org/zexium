struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;
[[vk::binding(3, 0)]] Texture2D<float4> map_tex;
[[vk::binding(4, 0)]] SamplerState map_sampler;
// 画像を繰り返して敷く。`at` は画像の画素位置。返り値は乗算済みアルファ。
float4 tiled(Interpolated<float4> image, Filter filtering, float2 at)
{
    float4 c = image.SampleLevel(filtering, frac(at / tex_dims(image)), 0.0);
    return float4(c.rgb * c.a, c.a);
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 src = input_tex.Sample(input_sampler, in.uv);
    float2 size = tex_dims(map_tex);
    // 画像が未指定のときは 1x1 の代替テクスチャが渡る。
    if (size.x <= 1.0 && size.y <= 1.0) return src;
    float2 pixel = in.uv * tex_dims(input_tex);
    float4 bounds = u.frame.bounds;
    float2 low = bounds.xy - float2(u.p[1].w, u.p[1].y);
    float2 high = bounds.xy + bounds.zw + float2(u.p[2].x, u.p[1].z);
    float2 at = (pixel - low - float2(u.p[0].y, u.p[0].z)) / max(u.p[1].x / 100.0, 0.001);
    float4 back = tiled(map_tex, map_sampler, at) * box_coverage(pixel, low, high) * (u.p[0].w / 100.0);
    return over(src, back);
}
