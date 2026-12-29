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
    float4 time;   // x: クリップ内フレーム, y: クリップのフレーム数, z: fps, w: オブジェクト固有の種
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

// 反復の進行率。値は from + (to - from) * この値。中心合わせでは -0.5..0.5。
float repeat_rate(EffectFrame frame, float span, int type, int mode, bool centering)
{
    float rate;
    float shift = centering ? 0.5 : 0.0;
    if (span <= 0.0)
    {
        rate = (int(frame.time.x) % 2) != 0 ? 1.0 : 0.0;
    }
    else
    {
        float seconds = frame.time.x / max(frame.time.z, 1.0);
        if (centering && (mode == 2 || type == 11)) seconds += span / 4.0;
        if (type == 11)
        {
            float phase = frac((seconds + 1e-6) / span);
            rate = phase >= 0.25 && phase < 0.75 ? 1.0 : 0.0;
        }
        else
        {
            float phase = frac(seconds / span) * 2.0;
            rate = ease(type, mode, phase < 1.0 ? phase : 2.0 - phase);
        }
    }
    return rate - shift;
}

float random_unit(uint seed, uint channel, int step)
{
    uint h = seed * 0x9E3779B9u ^ channel * 0x85EBCA6Bu ^ uint(step) * 0xC2B2AE35u;
    h = (h ^ (h >> 16)) * 0x7FEB352Du;
    h = (h ^ (h >> 15)) * 0x846CA68Bu;
    h ^= h >> 16;
    return float(h >> 8) / 16777216.0;
}

// 間隔ごとの乱数を3次補間（A = -0.5）した値。間隔0はフレームごとの乱数。
float random_rate(EffectFrame frame, float span, uint channel)
{
    uint seed = uint(frame.time.w);
    if (span <= 0.0) return random_unit(seed, channel, int(frame.time.x));
    float position = frame.time.x / max(frame.time.z, 1.0) / span;
    int base = int(position);
    float sum = 0.0;
    for (int i = -2; i <= 2; i++)
    {
        float d = abs(float(base + i) - position);
        float weight = d < 1.0 ? (1.5 * d - 2.5) * d * d + 1.0 : d < 2.0 ? ((-0.5 * d + 2.5) * d - 4.0) * d + 2.0 : 0.0;
        sum += random_unit(seed, channel, base + i) * weight;
    }
    return sum;
}

// 傾斜の基準点（外接矩形の中心が原点）。mode: Center, Top, Bottom, Left, Right, Custom。
float2 skew_pivot(EffectFrame frame, int mode, float2 custom)
{
    float2 half_size = frame.bounds.zw * 0.5;
    switch (mode)
    {
    case 1: return float2(0.0, -half_size.y);
    case 2: return float2(0.0, half_size.y);
    case 3: return float2(-half_size.x, 0.0);
    case 4: return float2(half_size.x, 0.0);
    case 5: return custom;
    default: return float2(0.0, 0.0);
    }
}

// 傾斜→拡大→回転→移動（角度は度、長さは画素、中心は外接矩形の中心）の逆変換。
// 画素 uv に写る元画像の uv を返す。写るものがない場合は画面外の値。
float2 transform_source(EffectFrame frame, float2 uv, float2 dims, float2 move, float2 scale, float degrees,
                        float2 skew, float2 pivot)
{
    float2 center = frame.bounds.xy + frame.bounds.zw * 0.5;
    float2 p = uv * dims - center - move;
    float c = cos(radians(degrees));
    float s = sin(radians(degrees));
    p = float2(p.x * c + p.y * s, p.y * c - p.x * s);
    if (abs(scale.x) < 1e-6 || abs(scale.y) < 1e-6) return float2(-1.0, -1.0);
    p /= scale;
    float2 t = tan(radians(skew));
    float det = 1.0 - t.x * t.y;
    if (abs(det) < 1e-6) return float2(-1.0, -1.0);
    float2 q = p - pivot;
    p = float2(q.x - t.x * q.y, q.y - t.y * q.x) / det + pivot;
    return (p + center) / dims;
}

// 乗算済みアルファの重ね合わせ。
float4 over(float4 top, float4 bottom)
{
    return top + bottom * (1.0 - top.a);
}

// 画素 pixel（中心座標）が矩形 [low, high] に覆われる割合。
float box_coverage(float2 pixel, float2 low, float2 high)
{
    float2 covered = saturate(min(pixel + 0.5, high) - max(pixel - 0.5, low));
    return covered.x * covered.y;
}

float inside(float2 uv)
{
    return all(uv >= 0.0) && all(uv <= 1.0) ? 1.0 : 0.0;
}

// Dual Kawase の1段。step_info = (段の向き -1:縮小 -2:拡大, 標本間隔, 端の固定, 元画像との混合率)。
float4 kawase_tap(Interpolated<float4> image, Filter filtering, float2 at, bool hard, float2 low, float2 high)
{
    if (hard) at = clamp(at, low, high);
    return image.Sample(filtering, at) * inside(at);
}

float4 kawase_pass(Interpolated<float4> image, Interpolated<float4> source, Filter filtering, float2 uv,
                   float4 step_info, float4 bounds)
{
    float2 texel = 1.0 / tex_dims(image);
    float2 canvas = tex_dims(source);
    float2 low = (bounds.xy + 0.5) / canvas;
    float2 high = (bounds.xy + bounds.zw - 0.5) / canvas;
    bool hard = step_info.z > 0.5;
    float2 d = texel * step_info.y;
    float4 sum;
    if (step_info.x > -1.5)
    {
        sum = kawase_tap(image, filtering, uv, hard, low, high) * 4.0
            + kawase_tap(image, filtering, uv + float2(d.x, d.y), hard, low, high)
            + kawase_tap(image, filtering, uv + float2(-d.x, d.y), hard, low, high)
            + kawase_tap(image, filtering, uv + float2(d.x, -d.y), hard, low, high)
            + kawase_tap(image, filtering, uv - d, hard, low, high);
        sum /= 8.0;
    }
    else
    {
        float2 h = d * 0.5;
        sum = kawase_tap(image, filtering, uv + float2(d.x, 0.0), hard, low, high)
            + kawase_tap(image, filtering, uv - float2(d.x, 0.0), hard, low, high)
            + kawase_tap(image, filtering, uv + float2(0.0, d.y), hard, low, high)
            + kawase_tap(image, filtering, uv - float2(0.0, d.y), hard, low, high)
            + (kawase_tap(image, filtering, uv + float2(h.x, h.y), hard, low, high)
               + kawase_tap(image, filtering, uv + float2(-h.x, h.y), hard, low, high)
               + kawase_tap(image, filtering, uv + float2(h.x, -h.y), hard, low, high)
               + kawase_tap(image, filtering, uv - h, hard, low, high)) * 2.0;
        sum /= 12.0;
    }
    if (step_info.w < 1.0) sum = lerp(source.Sample(filtering, uv), sum, step_info.w);
    return sum;
}

// ジャンプ1回分の移動（xy）と拡大率（zw）。ground_first は着地の潰れを先に行う。
float4 jump_motion(float time, float total_time, float period, float interval, float jump_height, float stretch,
                   float distortion, float2 goal, float height, bool ground_first)
{
    float cycle = period + interval;
    float jumps = cycle == 0.0 ? 0.0 : total_time / cycle;
    int done = cycle == 0.0 ? 0 : int(time / cycle);
    float local = time - cycle * float(done);
    float air = ground_first ? clamp(local - interval, 0.0, period) : min(period, local);
    float air_rate = period == 0.0 ? 0.0 : air / period;
    bool grounded = ground_first ? local < interval : local >= period;
    float ground_time = ground_first ? local : local - period;
    float ground_rate = interval == 0.0 ? 0.0 : ground_time / interval;
    float lift = grounded ? -distortion * sin(ground_rate * 3.14159265) : jump_height * sin(air_rate * 3.14159265);
    float scale_y = height == 0.0 ? 1.0 : (height + min(lift * 2.0, stretch)) / height;
    float scale_x = scale_y == 0.0 ? 1.0 : 1.0 / scale_y;
    float2 per_jump = jumps == 0.0 ? float2(0.0, 0.0) : goal / jumps;
    float2 moved = per_jump * (float(done) + air_rate);
    return float4(moved.x, moved.y - lift, scale_x, scale_y);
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
