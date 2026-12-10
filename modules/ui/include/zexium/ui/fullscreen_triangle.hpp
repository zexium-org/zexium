#pragma once
#include <array>
#include <rhi/qrhi.h>

namespace zexium::UI {

inline constexpr int kFullscreenVertexCount = 3;
inline constexpr int kFullscreenVertexFloats = 4;

/// 全画面三角形。xy はクリップ空間補正済み、zw はテクスチャ UV（左上原点）。
[[nodiscard]] auto fullscreenTriangleData(const QRhi &rhi) -> std::array<float, kFullscreenVertexCount * kFullscreenVertexFloats>;

/// fullscreenTriangleData と対応する頂点入力レイアウト（location 0: 位置, location 1: UV）。
[[nodiscard]] auto fullscreenVertexLayout() -> QRhiVertexInputLayout;

} // namespace zexium::UI
