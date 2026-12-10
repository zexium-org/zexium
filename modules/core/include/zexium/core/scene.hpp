#pragma once
#include <set>
#include <string>
#include <zexium/core/clip.hpp>
#include <zexium/core/identified_vector.hpp>
#include <zexium/core/ids.hpp>

namespace zexium::Core {

struct GridSettings {
    std::string mode = "Auto";
    double bpm = 120.0;
    double offset = 0.0;
    int interval = 10;
    int subdivision = 4;
    bool enableSnap = true;
    int magneticSnapRange = 10;

    friend auto operator==(const GridSettings &, const GridSettings &) -> bool = default;
};

struct Scene {
    SceneId id{};
    std::string name;
    int width = 1920;
    int height = 1080;
    double fps = 60.0;
    FrameCount totalFrames{300};
    FrameIndex start{};
    FrameCount duration{};
    GridSettings grid;
    std::set<LayerIndex> lockedLayers;
    std::set<LayerIndex> hiddenLayers;
    IdentifiedVector<ClipId, Clip> clips;

    friend auto operator==(const Scene &, const Scene &) -> bool = default;
};

} // namespace zexium::Core
