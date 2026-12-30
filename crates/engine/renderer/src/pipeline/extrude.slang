import ngpu_std;

struct Uniforms {
    float4x4 mvp;
    // 画像の NDC を面の座標へ写す同次行列の行。
    float4 rows[3];
    // 画像の幅と高さ、行列の z の単位で表した厚み、側面の明るさ。
    float4 shape;
    // 不透明とみなすアルファ、升目の画素数、横の升目の数、面の不透明度。
    float4 grid;
};

struct VertexOutput {
    float4 position : SV_Position;
    float2 pixel : TEXCOORD0;
    // 側面の明るさ。表と裏は負。
    nointerpolation float shade : TEXCOORD1;
};

float4 texel(Interpolated<float4> image, float2 pixel, float2 size) {
    if (any(pixel < 0.0) || any(pixel >= size)) { return float4(0.0); }
    return image.Load(int3(int2(pixel), 0));
}

VertexOutput place(Uniforms u, float2 pixel, float z, float shade) {
    float3 ndc = float3(pixel.x / u.shape.x * 2.0 - 1.0, 1.0 - pixel.y / u.shape.y * 2.0, 1.0);
    float3 at = float3(dot(u.rows[0].xyz, ndc), dot(u.rows[1].xyz, ndc), dot(u.rows[2].xyz, ndc));
    VertexOutput result;
    result.position = mul(u.mvp, float4(at.xy / at.z, z, 1.0));
    result.pixel = pixel;
    result.shade = shade;
    return result;
}

[ngpu_vertex]
VertexOutput vs_main(Interpolated<float4> image, BufRO<Uniforms> uniforms, uint index,
                     VertexId vertex_id) {
    Uniforms u = uniforms[index];
    float2 size = u.shape.xy;
    float half_depth = u.shape.z * 0.5;
    static const float2 quad[6] = {
        float2(0, 0), float2(1, 0), float2(1, 1), float2(0, 0), float2(1, 1), float2(0, 1)
    };
    uint cells = uint(u.grid.z) * (uint(ceil(size.y / u.grid.y)) + 1u);
    // 半透明の縁が側面へ重なるように、側面を先に描く。
    uint side = vertex_id.value;
    if (side >= cells * 12u) {
        uint face = side - cells * 12u;
        return place(u, quad[face % 6u] * size, face < 6u ? half_depth : -half_depth, -1.0);
    }

    // 升目の 4 隅 (左上、右上、右下、左下)。画像の外側 1 升も調べて、縁の輪郭を閉じる。
    uint cell = side / 12u;
    float2 corner = float2(float(cell % uint(u.grid.z)), float(cell / uint(u.grid.z))) - 1.0;
    static const float2 offset[4] = { float2(0, 0), float2(1, 0), float2(1, 1), float2(0, 1) };
    float alpha[4];
    uint bits = 0u;
    for (uint i = 0u; i < 4u; i++) {
        alpha[i] = texel(image, (corner + offset[i]) * u.grid.y + 0.5, size).a;
        if (alpha[i] >= u.grid.x) { bits |= 1u << i; }
    }
    // 輪郭の線分を、始点と終点の辺 (0 上、1 右、2 下、3 左) で表す。
    static const int2 segments[32] = {
        int2(-1), int2(-1), int2(3, 0), int2(-1), int2(0, 1), int2(-1), int2(3, 1), int2(-1),
        int2(1, 2), int2(-1), int2(3, 0), int2(1, 2), int2(0, 2), int2(-1), int2(3, 2), int2(-1),
        int2(2, 3), int2(-1), int2(2, 0), int2(-1), int2(0, 1), int2(2, 3), int2(2, 1), int2(-1),
        int2(1, 3), int2(-1), int2(1, 0), int2(-1), int2(0, 3), int2(-1), int2(-1), int2(-1)
    };
    uint local = side % 12u;
    int2 edges = segments[bits * 2u + local / 6u];
    VertexOutput hidden = { float4(0, 0, 0, 1), float2(0), 0.0 };
    if (edges.x < 0) { return hidden; }

    float2 ends[2];
    float2 inner[2];
    for (uint e = 0u; e < 2u; e++) {
        uint from = uint(edges[e]);
        uint to = (from + 1u) % 4u;
        float t = saturate((u.grid.x - alpha[from]) / (alpha[to] - alpha[from]));
        ends[e] = (corner + lerp(offset[from], offset[to], t)) * u.grid.y + 0.5;
        inner[e] = (corner + offset[alpha[from] >= u.grid.x ? from : to]) * u.grid.y + 0.5;
    }
    float2 along = normalize(ends[1] - ends[0] + 1e-6);
    float2 normal = float2(along.y, -along.x);
    float shade = u.shape.w * (0.7 + 0.3 * abs(dot(normal, float2(0.6, 0.8))));
    static const uint pick[6] = { 0u, 1u, 1u, 0u, 1u, 0u };
    static const float depth_side[6] = { -1.0, -1.0, 1.0, -1.0, 1.0, 1.0 };
    uint v = local % 6u;
    VertexOutput result = place(u, ends[pick[v]], depth_side[v] * half_depth, shade);
    // 色は線分の内側の画素から取る。
    result.pixel = inner[pick[v]];
    return result;
}

[ngpu_fragment]
float4 fs_main(Interpolated<float4> image, BufRO<Uniforms> uniforms, uint index,
               VertexOutput input) : SV_Target {
    Uniforms u = uniforms[index];
    float4 color = texel(image, input.pixel, u.shape.xy);
    if (input.shade < 0.0) {
        if (color.a <= 0.004) { discard; }
        return color;
    }
    if (color.a <= 0.0) { discard; }
    return float4(color.rgb / color.a * input.shade, 1.0) * u.grid.w;
}
