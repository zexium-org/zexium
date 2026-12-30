struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float size = u.p[0].x;
    float2 dims = tex_dims(input_tex);
    float cell = max(size, 1.0);
    if (cell <= 1.0) return input_tex.Sample(input_sampler, in.uv);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    float2 origin = floor(p / cell) * cell + center;
    float2 low = max(origin, u.frame.bounds.xy);
    float2 span = min(origin + cell, u.frame.bounds.xy + u.frame.bounds.zw) - low;
    if (any(span <= 0.0)) return float4(0.0);
    float4 sum = input_tex.SampleLevel(input_sampler, (low + span * 0.5) / dims, 0.0);
    for (int i = 0; i < 4; i++)
    {
        float2 rate = float2((i & 1) == 0 ? 1.0 : 2.0, (i & 2) == 0 ? 1.0 : 2.0) / 3.0;
        sum += input_tex.SampleLevel(input_sampler, (low + span * rate) / dims, 0.0);
    }
    return sum / 5.0 * inside(in.uv) * box_coverage(in.uv * dims, u.frame.bounds.xy, u.frame.bounds.xy + u.frame.bounds.zw);
}
