// ephekta が作った押し出しメッシュを描く。頂点の形式は `zexium_ephekta::Mesh`。
import ngpu_std;

struct Uniforms {
    // 画像の幅と高さ、投影の `clip_z = z * w + w項` の係数 2 つ。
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

struct Vertex {
    float3 position;
    float2 pixel;
    // 側面の明るさ。表と裏は負。
    float shade;
};

static const uint SEGMENTS = 131072u;

// 三角形の並びの `id` 番目。壁は線分ごとに 6 頂点、最後の 12 頂点は表と裏。
Vertex vertex_at(BufRO<float4> geometry, uint id, float2 size) {
    float3 extrusion = geometry[0].xyz;
    Vertex result;
    if (id >= SEGMENTS * 6u) {
        static const uint QUAD[6] = { 0u, 1u, 2u, 0u, 2u, 3u };
        static const float2 CORNER[4] = { float2(0, 0), float2(1, 0), float2(1, 1), float2(0, 1) };
        uint v = id - SEGMENTS * 6u;
        uint corner = QUAD[v % 6u];
        result.position = geometry[1u + corner].xyz + (v < 6u ? extrusion : float3(0.0));
        result.pixel = CORNER[corner] * size;
        result.shade = -1.0;
        return result;
    }
    static const uint END[6] = { 0u, 1u, 1u, 0u, 1u, 0u };
    static const bool FRONT[6] = { false, false, true, false, true, true };
    uint record = 5u + id / 6u * 3u;
    uint v = id % 6u;
    float4 a = geometry[record];
    float4 b = geometry[record + 1u];
    float4 c = geometry[record + 2u];
    result.position = (END[v] == 0u ? a.xyz : b.xyz) + (FRONT[v] ? extrusion : float3(0.0));
    result.pixel = END[v] == 0u ? float2(a.w, b.w) : c.xy;
    result.shade = c.z;
    return result;
}

[ngpu_vertex]
VertexOutput vs_main(Interpolated<float4> image, BufRO<float4> geometry, BufRO<Uniforms> uniforms,
                     uint index, VertexId vertex_id) {
    Vertex vertex = vertex_at(geometry, vertex_id.value, uniforms[index].size.xy);
    float4 position = float4(vertex.position, vertex.shade);
    float2 size = uniforms[index].size.xy;
    float w = position.z;
    float2 clip = float2(position.x / size.x * 2.0 - w, w - position.y / size.y * 2.0);
    VertexOutput result;
    // 画面の合成と同じ深度。近い面より手前は切り取られる。
    result.position = float4(clip, uniforms[index].size.z * w + uniforms[index].size.w, w);
    result.pixel = vertex.pixel;
    result.depth = w;
    result.shade = position.w;
    result.opacity = geometry[0].w;
    return result;
}

[ngpu_fragment]
FragmentOutput fs_main(Interpolated<float4> image, BufRO<float4> geometry,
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
