#pragma once
#include <QPointF>
#include <QSize>
#include <array>
#include <functional>
#include <optional>
#include <span>
#include <vector>
#include <zexium/ui/composite_snapshot.hpp>

namespace zexium::UI {

/// 画面 UV（左上原点, 0..1）→ 入力テクスチャ UV の 3x3 同次行列。行優先。
using Homography = std::array<float, 9>;

struct DrawItem {
    int clipId = 0;
    int layer = 0;
    Homography screenToTexture{};
    float opacity = 1.0F;
    int blendMode = 0;
    /// クリッピング元の DrawItem インデックス。-1 はマスクなし。
    int maskIndex = -1;
    /// 入力テクスチャへ適用するフィルターチェーン。参照先は buildDrawList へ渡した CompositeSnapshot が所有する（描画完了まで生存させる）。
    std::span<const EffectSnapshot> effects;
};

/// clipId のテクスチャサイズ。未準備は空サイズ。
using TextureSizeLookup = std::function<QSize(int clipId)>;

/// group が layer のクリップへ作用するか。作用範囲は layer in (group.layer, group.layer + layerCount]。
[[nodiscard]] auto groupCovers(const GroupSnapshot &group, int layer) -> bool;

/// 描画順（レイヤー昇順、同一レイヤーはスナップショット順）の DrawItem 列を生成する。
/// 入力: snapshot.groups は layer 昇順。
[[nodiscard]] auto buildDrawList(const CompositeSnapshot &snapshot, const TextureSizeLookup &sizeOf) -> std::vector<DrawItem>;

/// 画面 UV をテクスチャ UV へ写す。カメラ背面（w <= 0）は std::nullopt。
[[nodiscard]] auto mapPoint(const Homography &homography, QPointF screenUv) -> std::optional<QPointF>;

} // namespace zexium::UI
