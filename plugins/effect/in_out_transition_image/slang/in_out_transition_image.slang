struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;
[[vk::binding(3, 0)]] Texture2D<float4> map_tex;
[[vk::binding(4, 0)]] SamplerState map_sampler;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 src = input_tex.Sample(input_sampler, in.uv);
    float2 size = tex_dims(map_tex);
    // 画像が未指定のときは 1x1 の代替テクスチャが渡る。
    if (size.x <= 1.0 && size.y <= 1.0) return src;
    float2 pixel = in.uv * tex_dims(input_tex);
    float4 bounds = u.frame.bounds;
    float seconds = u.p[2].y;
    float rise = in_out_rate(u.frame, u.p[1].y > 0.5, false, seconds);
    float fall = in_out_rate(u.frame, false, u.p[1].w > 0.5, seconds);
    float linear_rate = min(rise, fall);
    if (linear_rate >= 1.0) return src;
    bool reversed = fall < rise ? u.p[2].x > 0.5 : u.p[1].z > 0.5;
    float rate = saturate(ease(int(u.p[2].z), int(u.p[2].w), linear_rate));

    // 画像を回転し、外接矩形を覆う大きさにする。
    float c = cos(radians(u.p[0].z));
    float s = sin(radians(u.p[0].z));
    float2 extent = bounds.zw;
    float2 mask = u.p[0].w > 0.5 ? size : extent;
    float2 needed = float2(extent.x * abs(c) + extent.y * abs(s), extent.x * abs(s) + extent.y * abs(c));
    float cover = u.p[1].x > 0.5 ? length(extent) / max(min(mask.x, mask.y), 1.0)
                                 : max(needed.x / max(mask.x, 1.0), needed.y / max(mask.y, 1.0));
    float2 q = pixel - (bounds.xy + extent * 0.5);
    q = float2(q.x * c + q.y * s, q.y * c - q.x * s) / max(cover, 1e-6);
    float2 uv = q / max(mask, float2(1.0)) + 0.5;
    float3 sampled = map_tex.SampleLevel(map_sampler, saturate(uv), 0.0).rgb;
    float level = dot(sampled, float3(0.299, 0.587, 0.114));
    if (reversed) level = 1.0 - level;
    float softness = saturate(u.p[0].y / 100.0);
    float shown = softness <= 0.0 ? (level < rate ? 1.0 : 0.0)
                                  : saturate((rate * (1.0 + softness) - level) / softness);
    return src * shown;
}
