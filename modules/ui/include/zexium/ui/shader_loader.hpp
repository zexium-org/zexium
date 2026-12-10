#pragma once
#include <QLatin1StringView>
#include <optional>
#include <rhi/qshader.h>

namespace zexium::UI {

/// common/shaders/<name>.qsb を読み込む。ファイル欠落・不正時は std::nullopt。
[[nodiscard]] auto loadCommonShader(QLatin1StringView name) -> std::optional<QShader>;

/// effects/<name>.qsb を読み込む。ファイル欠落・不正時は std::nullopt。
[[nodiscard]] auto loadEffectShader(QLatin1StringView name) -> std::optional<QShader>;

} // namespace zexium::UI
