#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float countX;
    float countY;
    float intervalX;
    float intervalY;
    float mirror;
    float targetWidth;
    float targetHeight;
};

void main() {
    vec2 tc = qt_TexCoord0;
    
    float gapX = intervalX / targetWidth;
    float gapY = intervalY / targetHeight;
    
    float tileW = 1.0 / countX;
    float tileH = 1.0 / countY;
    
    float tileIndexX = floor(tc.x / tileW);
    float tileIndexY = floor(tc.y / tileH);
    
    float localX = (tc.x - tileIndexX * tileW) / tileW;
    float localY = (tc.y - tileIndexY * tileH) / tileH;
    
    
    if (mirror > 0.5) {
        if (mod(tileIndexX, 2.0) >= 1.0) localX = 1.0 - localX;
        if (mod(tileIndexY, 2.0) >= 1.0) localY = 1.0 - localY;
    }
    
    vec2 newTc = vec2(localX, localY);
    
    fragColor = texture(source, newTc) * qt_Opacity;
}