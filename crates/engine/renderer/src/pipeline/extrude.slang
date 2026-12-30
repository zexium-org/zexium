// ephekta が作った押し出しメッシュを描く。頂点の形式は `zexium_ephekta::Mesh`。
import ngpu_std;

struct Uniforms {
    // 画像の幅と高さ。
    float4 size;
};

struct VertexOutput {
    float4 position : SV_Position;
    float2 pixel : TEXCOORD0;
    // 視点からの奥行き。
    float depth : TEXCOORD1;
    // 側面の明るさ。表と裏は負。
    nointerpolation float shade : TEXCOORD2;
    nointerpolation float opacity : TEXCOORD3;
};

struct FragmentOutput {
    float4 color : SV_Target0;
    float4 depth : SV_Target1;
};

[ngpu_vertex]
VertexOutput vs_main(Interpolated<float4> image, BufRO<float4> vertices, BufRO<Uniforms> uniforms,
                     uint index, VertexId vertex_id) {
    float4 position = vertices[vertex_id.value * 2u];
    float4 attributes = vertices[vertex_id.value * 2u + 1u];
    float2 size = uniforms[index].size.xy;
    float w = position.z;
    float2 clip = float2(position.x / size.x * 2.0 - w, w - position.y / size.y * 2.0);
    VertexOutput result;
    // 深度値 1 - 1/w は奥行きに対して単調に増える。奥行き 1 より手前は切り取られる。
    result.position = float4(clip, w - 1.0, w);
    result.pixel = attributes.xy;
    result.depth = w;
    result.shade = position.w;
    result.opacity = attributes.z;
    return result;
}

[ngpu_fragment]
FragmentOutput fs_main(Interpolated<float4> image, BufRO<float4> vertices,
                       BufRO<Uniforms> uniforms, uint index, VertexOutput input) {
    float4 color = image.Load(int3(int2(input.pixel), 0));
    FragmentOutput result;
    result.depth = float4(input.depth, 0.0, 0.0, 1.0);
    if (input.shade < 0.0) {
        if (color.a <= 0.004) { discard; }
        result.color = color;
        return result;
    }
    if (color.a <= 0.0) { discard; }
    result.color = float4(color.rgb / color.a * input.shade, 1.0) * input.opacity;
    return result;
}
