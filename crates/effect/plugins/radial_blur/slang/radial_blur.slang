struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float blur = u.p[0].x;
    float x = u.p[0].y;
    float y = u.p[0].z;
    float hard = u.p[0].w;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5 + float2(x, y);
    float2 d = (in.uv * dims - center) * blur * 0.01;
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
    return sum / count;
}
