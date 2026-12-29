// ABI v2 エフェクト prelude（ngpu Slang）。
// フラグメントは `fs_main(VertexOutput in)` を定義し、
// `input_tex` / `input_sampler` / `u`（uniform）/ 任意で
// `map_tex` / `map_sampler` を参照できる。ホストがこれらを
// bindless引数へ変換してコンパイルする。
import ngpu_std;

// 実行文脈。参照するシェーダーは uniform の末尾へ
// `struct Uniforms { float4 p[N]; EffectFrame frame; };`（N はパラメータ数/4 の切上げ、最小1）
// と宣言する。
struct EffectFrame
{
    float4 time;   // x: クリップ内フレーム, y: クリップのフレーム数, z: fps
    float4 bounds; // オブジェクトの外接矩形（画素）: x, y, 幅, 高さ
};

// 補間。type: Linear, Sine, Quad, Cubic, Quart, Quint, Expo, Circ, Back, Elastic, Bounce, Jump。
float ease_base(int type, float t)
{
    if (t == 0.0) return 0.0;
    if (t == 1.0) return 1.0;
    switch (type)
    {
    case 1: return 1.0 - cos(1.5707963 * t);
    case 2: return t * t;
    case 3: return t * t * t;
    case 4: return t * t * t * t;
    case 5: return t * t * t * t * t;
    case 6: return pow(2.0, -(1.0 - t) * 10.0);
    case 7: return 1.0 - sqrt(max(0.0, 1.0 - t * t));
    case 8: return t * t * (2.70158 * t - 1.70158);
    case 9: return t * t * (((56.0 * t - 105.0) * t + 60.0) * t - 10.0);
    case 10:
    {
        int num = 0;
        int step = 4;
        for (int i = 0; i < 4; i++)
        {
            step -= 1;
            num = 1 << step;
            if (t >= float(num - 1) / 11.0) break;
        }
        float d = float(num * 3 - 2) / 22.0 - t;
        return 1.0 / pow(4.0, float(3 - step)) - 7.5625 * d * d;
    }
    case 11: return t < 1.0 ? 0.0 : 1.0;
    default: return t;
    }
}

// mode: In, Out, InOut, OutIn。
float ease(int type, int mode, float t)
{
    if (mode == 1) return 1.0 - ease_base(type, 1.0 - t);
    if (mode == 2)
    {
        if (type == 11) return t < 0.5 ? 0.0 : 1.0;
        return t < 0.5 ? ease_base(type, t * 2.0) / 2.0 : 1.0 - ease_base(type, 2.0 - 2.0 * t) / 2.0;
    }
    if (mode == 3)
    {
        return t < 0.5 ? 0.5 - ease_base(type, 1.0 - t * 2.0) / 2.0 : 0.5 + ease_base(type, t * 2.0 - 1.0) / 2.0;
    }
    return ease_base(type, t);
}

// 登場退場の進行率。0 は効果の端、1 は通常状態。
float in_out_rate(EffectFrame frame, bool is_in, bool is_out, float seconds)
{
    if (seconds <= 0.0) return 1.0;
    float fps = max(frame.time.z, 1.0);
    float position = frame.time.x / fps;
    float total = frame.time.y / fps;
    float in_rate = is_in ? saturate(position / seconds) : 1.0;
    float out_rate = is_out ? saturate((total - position) / seconds) : 1.0;
    return min(in_rate, out_rate);
}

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
