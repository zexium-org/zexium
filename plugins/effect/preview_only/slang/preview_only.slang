struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    // usage: 0 export, 1 playing, 2 paused.
    int usage = int(u.frame.usage.x);
    bool shown = (usage == 1 && u.p[0].x > 0.5) || (usage == 2 && u.p[0].y > 0.5);
    return shown ? input_tex.Sample(input_sampler, in.uv) : float4(0.0);
}
