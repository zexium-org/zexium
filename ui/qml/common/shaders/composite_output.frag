#version 440
layout(location = 0) in vec2 vUv;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform Params {
    vec4 background; // sRGB
};
layout(binding = 1) uniform sampler2D composed;

vec3 srgbToLinear(vec3 c) {
    vec3 low = c / 12.92;
    vec3 high = pow((c + 0.055) / 1.055, vec3(2.4));
    return mix(high, low, vec3(lessThanEqual(c, vec3(0.04045))));
}

vec3 linearToSrgb(vec3 c) {
    vec3 low = c * 12.92;
    vec3 high = 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055;
    return mix(high, low, vec3(lessThanEqual(c, vec3(0.0031308))));
}

void main() {
    vec4 layer = texture(composed, vUv);
    vec3 rgb = layer.rgb + srgbToLinear(background.rgb) * (1.0 - layer.a);
    fragColor = vec4(linearToSrgb(clamp(rgb, 0.0, 1.0)), 1.0);
}
