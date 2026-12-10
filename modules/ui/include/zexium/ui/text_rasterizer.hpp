#pragma once
#include <QImage>
#include <zexium/ui/text_style.hpp>

namespace zexium::UI {

/// 縁取り・影・背景を含むテキストを RGBA8888 Premultiplied の QImage に描画する。副作用なし。
[[nodiscard]] auto rasterizeText(const TextStyle &style) -> QImage;

} // namespace zexium::UI
