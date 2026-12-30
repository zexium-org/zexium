struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float opacity = u.p[0].x;
    float thickness = u.p[0].y;
    float placement = u.p[0].z;
    float kind = u.p[0].w;
    float top = u.p[1].x;
    float bottom = u.p[1].y;
    float left = u.p[1].z;
    float right = u.p[1].w;
    float color_r = u.p[2].x;
    float color_g = u.p[2].y;
    float color_b = u.p[2].z;
    float color_a = u.p[2].w;
    float2 dims = tex_dims(input_tex);
    float2 pixel = in.uv * dims;
    float2 low = u.frame.bounds.xy;
    float2 high = low + u.frame.bounds.zw;
    float4 fill = float4(float3(color_r, color_g, color_b) * color_a, color_a);
    float4 source = input_tex.Sample(input_sampler, in.uv);
    if (high.x - low.x <= 1.0) return source;
    float2 inner_low = low - float2(left, top);
    float2 inner_high = high + float2(right, bottom);
    float2 outer_low = inner_low - thickness;
    float2 outer_high = inner_high + thickness;
    float coverage;
    switch (int(kind))
    {
    case 1: coverage = box_coverage(pixel, float2(inner_low.x, outer_low.y), float2(inner_high.x, inner_low.y)); break;
    case 2: coverage = box_coverage(pixel, float2(inner_low.x, inner_high.y), float2(inner_high.x, outer_high.y)); break;
    case 3: coverage = box_coverage(pixel, float2(outer_low.x, inner_low.y), float2(inner_low.x, inner_high.y)); break;
    case 4: coverage = box_coverage(pixel, float2(inner_high.x, inner_low.y), float2(outer_high.x, inner_high.y)); break;
    default: coverage = box_coverage(pixel, outer_low, outer_high) - box_coverage(pixel, inner_low, inner_high); break;
    }
    float4 line_color = fill * (saturate(coverage) * opacity / 100.0);
    return placement < 0.5 ? over(line_color, source) : over(source, line_color);
}
