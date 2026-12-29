struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float standard_deviation = u.p[0].x;
    float angle = u.p[0].y;
    float hard = u.p[0].z;
    float2 dims = tex_dims(input_tex);
    float2 axis = float2(cos(radians(angle)), sin(radians(angle))) / dims;
    float2 low = (u.frame.bounds.xy + 0.5) / dims;
    float2 high = (u.frame.bounds.xy + u.frame.bounds.zw - 0.5) / dims;
    // 1本の線上を最大129点で積分する。間隔が1画素を超える分は双線形補間で平均する。
    float step_length = max(1.0, standard_deviation * 3.0 / 64.0);
    int radius = int(ceil(standard_deviation * 3.0 / step_length));
    float4 sum = float4(0.0);
    float total = 0.0;
    for (int i = -radius; i <= radius; i++)
    {
        float d = float(i) * step_length;
        float w = standard_deviation > 0.0 ? exp(-0.5 * d * d / (standard_deviation * standard_deviation)) : 1.0;
        float2 at = in.uv + axis * d;
        if (hard > 0.5) at = clamp(at, low, high);
        sum += input_tex.SampleLevel(input_sampler, at, 0.0) * inside(at) * w;
        total += w;
    }
    return sum / total;
}
