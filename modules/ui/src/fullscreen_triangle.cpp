#include <zexium/ui/fullscreen_triangle.hpp>
#include <QMatrix4x4>
#include <QVector4D>

namespace zexium::UI {

auto fullscreenTriangleData(const QRhi &rhi) -> std::array<float, kFullscreenVertexCount * kFullscreenVertexFloats> {
    constexpr std::array<std::array<float, 4>, kFullscreenVertexCount> corners{{{-1.0F, -1.0F, 0.0F, 1.0F}, {3.0F, -1.0F, 2.0F, 1.0F}, {-1.0F, 3.0F, 0.0F, -1.0F}}};
    const QMatrix4x4 correction = rhi.clipSpaceCorrMatrix();
    std::array<float, kFullscreenVertexCount * kFullscreenVertexFloats> data{};
    for (size_t i = 0; i < corners.size(); ++i) {
        const QVector4D position = correction.map(QVector4D(corners[i][0], corners[i][1], 0.0F, 1.0F));
        data[(i * kFullscreenVertexFloats) + 0] = position.x();
        data[(i * kFullscreenVertexFloats) + 1] = position.y();
        data[(i * kFullscreenVertexFloats) + 2] = corners[i][2];
        data[(i * kFullscreenVertexFloats) + 3] = corners[i][3];
    }
    return data;
}

auto fullscreenVertexLayout() -> QRhiVertexInputLayout {
    QRhiVertexInputLayout layout;
    layout.setBindings({QRhiVertexInputBinding(kFullscreenVertexFloats * sizeof(float))});
    layout.setAttributes({QRhiVertexInputAttribute(0, 0, QRhiVertexInputAttribute::Float2, 0), QRhiVertexInputAttribute(0, 1, QRhiVertexInputAttribute::Float2, 2 * sizeof(float))});
    return layout;
}

} // namespace zexium::UI
