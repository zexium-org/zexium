#pragma once
#include <utility>
#include <vector>
#include <zexium/core/ids.hpp>
#include <zexium/core/interpolation.hpp>
#include <zexium/core/param_value.hpp>

namespace zexium::Core {

/// 1 点のキーフレーム。interpolation はこの点から次の点までの区間に適用する。
struct Keyframe {
    FrameIndex frame{};
    ParamValue value;
    Interpolation interpolation = Interpolation::none;
    EasingShape shape;
    /// custom 用のベジェ区間列（6 要素ずつ）。
    std::vector<double> bezier;
    /// random / alternate の変化間隔。
    FrameCount stepFrames{1};

    friend auto operator==(const Keyframe &, const Keyframe &) -> bool = default;
};

/// パラメータ 1 つ分のキーフレーム列。
/// 不変条件: start.frame は 0。points は frame 昇順で start.frame より後。
struct Track {
    Keyframe start;
    std::vector<Keyframe> points;

    /// キーフレームを持たない定数トラック。
    [[nodiscard]] static auto constant(ParamValue value) -> Track {
        Track track;
        track.start.value = std::move(value);
        return track;
    }

    friend auto operator==(const Track &, const Track &) -> bool = default;
};

} // namespace zexium::Core
