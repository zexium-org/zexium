struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float value = u.p[0].x;
    float x = u.p[0].y;
    float y = u.p[0].z;
    float hard = u.p[0].w;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5 + float2(x, y);
    float2 pixel = in.uv * dims;
    float2 d = (pixel - center) * 0.75;
    float len = length(d);
    if (len > 4000.0) { d *= 4000.0 / len; len = 4000.0; }
    float count = floor(max(len, 1.0));
    float2 low = (u.frame.bounds.xy + 0.5) / dims;
    float2 high = (u.frame.bounds.xy + u.frame.bounds.zw - 0.5) / dims;
    float4 sum = float4(0.0);
    for (int i = 0; i < int(count); i++)
    {
        float2 at = in.uv - d * (float(i) / count) / dims;
        if (hard > 0.5) at = clamp(at, low, high);
        sum += input_tex.SampleLevel(input_sampler, at, 0.0) * inside(at);
    }
    sum /= count;
    float amount = value / 100.0;
    float lum = dot(sum.rgb, float3(0.299, 0.587, 0.114));
    float cut = 1.0 - amount;
    float4 light = lum < cut || lum <= 0.0 ? float4(0.0) : sum * ((lum - cut) / lum);
    // 切り抜き範囲は、元の矩形から放射ブラーの矩形まで強さの2乗で広がる。
    float2 first = u.frame.bounds.xy;
    float2 last = first + u.frame.bounds.zw;
    float2 far_first = center + (first - center) * 4.0;
    float2 far_last = center + (last - center) * 4.0;
    float2 crop_first = lerp(first, min(first, far_first), amount * amount);
    float2 crop_last = lerp(last, max(last, far_last), amount * amount);
    return saturate(input_tex.Sample(input_sampler, in.uv) + light) * box_coverage(pixel, crop_first, crop_last);
}
