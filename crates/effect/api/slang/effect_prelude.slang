// ABI v2 エフェクト prelude（ngpu Slang）。
// フラグメントは `fs_main(VertexOutput in)` を定義し、
// `input_tex` / `input_sampler` / `u`（uniform）/ 任意で
// `map_tex` / `map_sampler` を参照できる。ホストがこれらを
// bindless引数へ変換してコンパイルする。
import ngpu_std;

struct VertexOutput
{
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

float2 tex_dims(Interpolated<float4> t)
{
    uint w = 0;
    uint h = 0;
    t.GetDimensions(w, h);
    return float2(float(w), float(h));
}

[ngpu_vertex]
VertexOutput vs_main(VertexId vertex_id)
{
    VertexOutput result;
    float x = float((vertex_id.value << 1u) & 2u);
    float y = float(vertex_id.value & 2u);
    result.position = float4(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    result.uv = float2(x, y);
    return result;
}
