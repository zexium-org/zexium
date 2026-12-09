#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float centerX;
    float centerY;
    float angle;
    float clipWidth;
    float blur;
    float targetWidth;
    float targetHeight;
};

#define PI 3.14159265359

void main() {
    vec2 tc = qt_TexCoord0;
    vec2 px = tc * vec2(targetWidth, targetHeight);
    
    vec2 center = vec2(targetWidth * 0.5, targetHeight * 0.5);
    
    vec2 origin = center + vec2(centerX, centerY);
    
    vec2 delta = px - origin;
    
    float rad = radians(angle);
    float c = cos(rad);
    float s = sin(rad);
    
    float dist = delta.x * c + delta.y * s;
    
    float alphaFactor = 0.0;
    float blurVal = max(blur, 0.001);

    if (clipWidth == 0.0) {
        alphaFactor = smoothstep(-blurVal, 0.0, dist);
    } else if (clipWidth > 0.0) {
        float halfWidth = clipWidth * 0.5;
        alphaFactor = smoothstep(0.0, blurVal, halfWidth - abs(dist));
    } else {
        float halfWidth = -clipWidth * 0.5;
        alphaFactor = smoothstep(0.0, blurVal, abs(dist) - halfWidth);
    }

    fragColor = texture(source, tc) * (qt_Opacity * alphaFactor);
}