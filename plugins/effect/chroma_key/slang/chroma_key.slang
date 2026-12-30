struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float key_r = u.p[0].x;
    float key_g = u.p[0].y;
    float key_b = u.p[0].z;
    float key_a = u.p[0].w;
    float tolerance = u.p[1].x;
    float feather = u.p[1].y;
    float invert = u.p[1].z;
    float4 c = input_tex.Sample(input_sampler, in.uv);
    if (c.a <= 0.0) return c;
    float d = length(c.rgb / c.a - float3(key_r, key_g, key_b)) * 0.57735;
    float t = tolerance / 100.0;
    float matte = feather > 0.5 ? smoothstep(t * 0.5, t * 1.5 + 1e-4, d) : (d <= t ? 0.0 : 1.0);
    return c * (invert > 0.5 ? 1.0 - matte : matte);
}
