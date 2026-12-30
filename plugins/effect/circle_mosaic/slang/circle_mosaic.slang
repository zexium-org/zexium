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
    float2 center = (floor(p / cell) + 0.5) * cell;
    float4 color = input_tex.Sample(input_sampler, (center + origin) / dims);
    return length(p - center) > 0.5 * cell ? float4(0.0, 0.0, 0.0, 0.0) : color;
}
