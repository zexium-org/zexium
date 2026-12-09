#version 440
layout(location = 0) in vec2 vUv;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform Params {
    vec4 row0;  // 画面 UV(左上原点) -> 入力テクスチャ UV の 3x3 同次行列（行ベクトル、w 未使用）
    vec4 row1;
    vec4 row2;
    vec4 misc;  // x: opacity
    ivec4 flags; // x: blendMode(0..15), y: useMask, z: ignoreBackground
};
layout(binding = 1) uniform sampler2D background;
layout(binding = 2) uniform sampler2D layerTex;
layout(binding = 3) uniform sampler2D maskTex;

// 以降のブレンド関数は effects/blend_layer.frag と同一。
vec3 blendMultiply(vec3 base, vec3 blend) {
    return base * blend;
}

vec3 blendScreen(vec3 base, vec3 blend) {
    return 1.0 - (1.0 - base) * (1.0 - blend);
}

vec3 blendOverlay(vec3 base, vec3 blend) {
    return mix(2.0 * base * blend, 1.0 - 2.0 * (1.0 - base) * (1.0 - blend), step(0.5, base));
}

vec3 blendAdd(vec3 base, vec3 blend) {
    return min(base + blend, vec3(1.0));
}

vec3 blendSubtract(vec3 base, vec3 blend) {
    return max(base - blend, vec3(0.0));
}

vec3 blendLighten(vec3 base, vec3 blend) {
    return max(base, blend);
}

vec3 blendDarken(vec3 base, vec3 blend) {
    return min(base, blend);
}


vec3 blendInvert(vec3 base, vec3 blend) {
    return 1.0 - base;
}

float blendSoftLight(float base, float blend) {
    return (blend <= 0.5) ? (base - (1.0 - 2.0 * blend) * base * (1.0 - base)) :
           (((base <= 0.25) ? (((16.0 * base - 12.0) * base + 4.0) * base) : sqrt(base)) - base) * (2.0 * blend - 1.0) + base;
}
vec3 blendSoftLight(vec3 base, vec3 blend) {
    return vec3(blendSoftLight(base.r, blend.r), blendSoftLight(base.g, blend.g), blendSoftLight(base.b, blend.b));
}

float blendHardLight(float base, float blend) {
    return (blend < 0.5) ? (2.0 * base * blend) : (1.0 - 2.0 * (1.0 - base) * (1.0 - blend));
}
vec3 blendHardLight(vec3 base, vec3 blend) {
    return vec3(blendHardLight(base.r, blend.r), blendHardLight(base.g, blend.g), blendHardLight(base.b, blend.b));
}

vec3 blendDifference(vec3 base, vec3 blend) {
    return abs(base - blend);
}


float getLuminosity(vec3 c) {
    return 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
}

vec3 setLuminosity(vec3 c, float l) {
    float d = l - getLuminosity(c);
    vec3 res = c + vec3(d);
    float lMin = min(min(res.r, res.g), res.b);
    float lMax = max(max(res.r, res.g), res.b);
    if (lMin < 0.0) {
        res = l + ((res - l) * l) / (l - lMin);
    }
    if (lMax > 1.0) {
        res = l + ((res - l) * (1.0 - l)) / (lMax - l);
    }
    return res;
}

float getSaturation(vec3 c) {
    return max(max(c.r, c.g), c.b) - min(min(c.r, c.g), c.b);
}

void setSaturationMinMax(inout float cMin, inout float cMid, inout float cMax, float s) {
    if (cMax > cMin) {
        cMid = (((cMid - cMin) * s) / (cMax - cMin));
        cMax = s;
    } else {
        cMid = 0.0;
        cMax = 0.0;
    }
    cMin = 0.0;
}

vec3 setSaturation(vec3 c, float s) {
    vec3 res = c;
    if (res.r <= res.g) {
        if (res.g <= res.b) {
            setSaturationMinMax(res.r, res.g, res.b, s);
        } else if (res.r <= res.b) {
            setSaturationMinMax(res.r, res.b, res.g, s);
        } else {
            setSaturationMinMax(res.b, res.r, res.g, s);
        }
    } else {
        if (res.r <= res.b) {
            setSaturationMinMax(res.g, res.r, res.b, s);
        } else if (res.g <= res.b) {
            setSaturationMinMax(res.g, res.b, res.r, s);
        } else {
            setSaturationMinMax(res.b, res.g, res.r, s);
        }
    }
    return res;
}

vec3 blendHue(vec3 base, vec3 blend) {
    return setLuminosity(setSaturation(blend, getSaturation(base)), getLuminosity(base));
}

vec3 blendSaturation(vec3 base, vec3 blend) {
    return setLuminosity(setSaturation(base, getSaturation(blend)), getLuminosity(base));
}

vec3 blendColor(vec3 base, vec3 blend) {
    return setLuminosity(blend, getLuminosity(base));
}

vec3 blendLuminosity(vec3 base, vec3 blend) {
    return setLuminosity(base, getLuminosity(blend));
}

void main() {
    vec4 bg = flags.z != 0 ? vec4(0.0) : texture(background, vUv);

    vec3 homogeneous = vec3(vUv, 1.0);
    vec3 p = vec3(dot(row0.xyz, homogeneous), dot(row1.xyz, homogeneous), dot(row2.xyz, homogeneous));
    vec2 uv = p.xy / (p.z > 0.0 ? p.z : 1.0);
    bool inside = p.z > 0.0 && uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

    // 入力は リニア・乗算済みアルファ。
    vec4 fg = texture(layerTex, clamp(uv, 0.0, 1.0)) * (inside ? 1.0 : 0.0);
    if (flags.y != 0) {
        fg *= texture(maskTex, vUv).a;
    }
    fg *= misc.x;

    float a = fg.a;
    vec3 s = a > 0.0 ? fg.rgb / a : vec3(0.0);
    vec3 b = bg.a > 0.0 ? bg.rgb / bg.a : vec3(0.0);

    vec3 blended = s;
    int blendMode = flags.x;
    if (blendMode == 1) {
        blended = blendScreen(b, s);
    } else if (blendMode == 2) {
        blended = blendMultiply(b, s);
    } else if (blendMode == 3) {
        blended = blendOverlay(b, s);
    } else if (blendMode == 4) {
        blended = blendAdd(b, s);
    } else if (blendMode == 5) {
        blended = blendSubtract(b, s);
    } else if (blendMode == 6) {
        blended = blendLighten(b, s);
    } else if (blendMode == 7) {
        blended = blendDarken(b, s);
    } else if (blendMode == 8) {
        blended = blendInvert(b, s);
    } else if (blendMode == 9) {
        blended = blendSoftLight(b, s);
    } else if (blendMode == 10) {
        blended = blendHardLight(b, s);
    } else if (blendMode == 11) {
        blended = blendDifference(b, s);
    } else if (blendMode == 12) {
        blended = blendHue(b, s);
    } else if (blendMode == 13) {
        blended = blendSaturation(b, s);
    } else if (blendMode == 14) {
        blended = blendColor(b, s);
    } else if (blendMode == 15) {
        blended = blendLuminosity(b, s);
    }

    // W3C Compositing: Cr = (1 - as) * Cb' + as * ((1 - ab) * Cs + ab * B(Cb, Cs))（Cb' は乗算済み）
    vec3 mixed = (1.0 - bg.a) * s + bg.a * blended;
    fragColor = vec4((1.0 - a) * bg.rgb + a * mixed, a + bg.a * (1.0 - a));
}
