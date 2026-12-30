struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float opacity = u.p[0].x;
    float radius = u.p[0].y;
    float background_only = u.p[0].z;
    float top = u.p[0].w;
    float bottom = u.p[1].x;
    float left = u.p[1].y;
    float right = u.p[1].z;
    float color_r = u.p[1].w;
    float color_g = u.p[2].x;
    float color_b = u.p[2].y;
    float color_a = u.p[2].z;
    float2 dims = tex_dims(input_tex);
    float2 pixel = in.uv * dims;
    float2 low = u.frame.bounds.xy;
    float2 high = low + u.frame.bounds.zw;
    float4 fill = float4(float3(color_r, color_g, color_b) * color_a, color_a);
    float2 a = low - float2(left, top);
    float2 b = high + float2(right, bottom);
    float2 box_low = min(a, b);
    float2 box_high = max(a, b);
    float2 half_size = (box_high - box_low) * 0.5;
    float r = min(radius, min(half_size.x, half_size.y));
    float2 d = abs(pixel - (box_low + half_size)) - half_size + r;
    float distance_to_edge = length(max(d, float2(0.0, 0.0))) + min(max(d.x, d.y), 0.0) - r;
    float coverage = r > 0.0 ? saturate(0.5 - distance_to_edge) : box_coverage(pixel, box_low, box_high);
    float4 background = fill * (coverage * opacity / 100.0);
    return background_only > 0.5 ? background : over(input_tex.Sample(input_sampler, in.uv), background);
}
