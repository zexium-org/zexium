struct Uniforms { float4 p[1]; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float2 dims = tex_dims(input_tex);
    float cell = max(u.p[0].x, 1.0);
    // 模様は画面中心を原点にする。
    float2 origin = dims * 0.5;
    float2 p = in.uv * dims - origin;
    float2 q = p / cell;
    float2 skewed = float2(q.x - 0.57735026 * q.y, 1.1547005 * q.y);
    float2 f = frac(skewed);
    float third = 1.0 >= f.x + f.y ? 1.0 / 3.0 : 2.0 / 3.0;
    float2 c = floor(skewed) + third;
    float2 center = float2((c.x + 0.5 * c.y) * cell, c.y * cell * 0.8660254);
    return input_tex.Sample(input_sampler, (center + origin) / dims);
}
