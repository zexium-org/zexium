#pragma once
#include <string>
#include <vector>
#include <zexium/core/effect_instance.hpp>
#include <zexium/core/ids.hpp>
#include <zexium/core/param_value.hpp>

namespace zexium::Core {

struct AudioPluginState {
    std::string id;
    bool enabled = true;
    ParamMap params;

    friend auto operator==(const AudioPluginState &, const AudioPluginState &) -> bool = default;
};

/// タイムライン上のクリップ。区間は [start, end())。
struct Clip {
    ClipId id{};
    SceneId sceneId{};
    std::string type;
    LayerIndex layer{};
    FrameIndex start{};
    FrameCount duration{};
    bool clipByUpperObject = false;
    ParamMap params;
    std::vector<EffectInstance> effects;
    std::vector<AudioPluginState> audioPlugins;

    [[nodiscard]] constexpr auto end() const noexcept -> FrameIndex { return start + duration; }

    friend auto operator==(const Clip &, const Clip &) -> bool = default;
};

} // namespace zexium::Core
