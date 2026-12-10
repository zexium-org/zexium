#pragma once
#include <map>
#include <string>
#include <zexium/core/param_value.hpp>
#include <zexium/core/track.hpp>

namespace zexium::Core {

/// クリップに付与されたエフェクト 1 つ分の値。effectId はレジストリ上のエフェクト種別。
struct EffectInstance {
    std::string effectId;
    bool enabled = true;
    ParamMap params;
    std::map<std::string, Track, std::less<>> tracks;

    friend auto operator==(const EffectInstance &, const EffectInstance &) -> bool = default;
};

} // namespace zexium::Core
