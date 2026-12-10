#pragma once
#include <zexium/core/strong_int.hpp>

namespace zexium::Core {

using ClipId = StrongInt<struct ClipIdTag>;
using SceneId = StrongInt<struct SceneIdTag>;
using LayerIndex = StrongInt<struct LayerIndexTag>;
/// タイムライン上の位置（フレーム番号）。
using FrameIndex = StrongInt<struct FrameIndexTag>;
/// フレーム数（長さ）。FrameIndex との加減算のみ許可する。
using FrameCount = StrongInt<struct FrameCountTag>;

[[nodiscard]] constexpr auto operator+(FrameIndex position, FrameCount length) noexcept -> FrameIndex { return FrameIndex{position.value() + length.value()}; }
[[nodiscard]] constexpr auto operator-(FrameIndex position, FrameCount length) noexcept -> FrameIndex { return FrameIndex{position.value() - length.value()}; }
[[nodiscard]] constexpr auto operator-(FrameIndex end, FrameIndex begin) noexcept -> FrameCount { return FrameCount{end.value() - begin.value()}; }
[[nodiscard]] constexpr auto operator+(FrameCount lhs, FrameCount rhs) noexcept -> FrameCount { return FrameCount{lhs.value() + rhs.value()}; }
[[nodiscard]] constexpr auto operator-(FrameCount lhs, FrameCount rhs) noexcept -> FrameCount { return FrameCount{lhs.value() - rhs.value()}; }

} // namespace zexium::Core
