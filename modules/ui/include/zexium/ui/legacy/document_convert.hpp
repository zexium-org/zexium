#pragma once
#include <QVariant>
#include <zexium/core/clip.hpp>
#include <zexium/core/param_value.hpp>
#include <zexium/core/scene.hpp>
#include <zexium/ui/timeline_types.hpp>

namespace zexium::UI {

/// bool / 整数 / 浮動小数 / 文字列のみ変換する。それ以外（無効値、リスト、マップ）は monostate。
[[nodiscard]] auto toParamValue(const QVariant &variant) -> Core::ParamValue;
[[nodiscard]] auto toParamMap(const QVariantMap &map) -> Core::ParamMap;

/// effects 内の nullptr は無視する。
[[nodiscard]] auto toCoreClip(const ClipData &clip) -> Core::Clip;
/// clips 内で ID が重複する 2 件目以降は捨てる。
[[nodiscard]] auto toCoreScene(const SceneData &scene) -> Core::Scene;

} // namespace zexium::UI
