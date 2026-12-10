#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <zexium/core/document.hpp>

using namespace zexium::Core;

namespace {
auto makeClip(int id, int start, int duration) -> Clip {
    Clip clip;
    clip.id = ClipId{id};
    clip.sceneId = SceneId{1};
    clip.type = "rect";
    clip.start = FrameIndex{start};
    clip.duration = FrameCount{duration};
    return clip;
}
} // namespace

TEST_CASE("Clip: end is start plus duration") { CHECK(makeClip(1, 10, 5).end() == FrameIndex{15}); }

TEST_CASE("Track::constant has a single start keyframe at frame 0") {
    const Track track = Track::constant(ParamValue{0.5});
    CHECK(track.start.frame == FrameIndex{0});
    CHECK(track.start.interpolation == Interpolation::none);
    CHECK(track.points.empty());
    CHECK(toDouble(track.start.value) == 0.5);
}

TEST_CASE("Scene defaults match the legacy scene data") {
    const Scene scene;
    CHECK(scene.width == 1920);
    CHECK(scene.height == 1080);
    CHECK(scene.fps == 60.0);
    CHECK(scene.totalFrames == FrameCount{300});
    CHECK(scene.grid.mode == "Auto");
    CHECK(scene.grid.interval == 10);
    CHECK(scene.grid.subdivision == 4);
    CHECK(scene.grid.enableSnap);
    CHECK(scene.grid.magneticSnapRange == 10);
}

TEST_CASE("Document::findClip resolves scene then clip") {
    Document document;
    Scene scene;
    scene.id = SceneId{1};
    REQUIRE(scene.clips.insert(makeClip(7, 0, 30)));
    REQUIRE(document.scenes.insert(std::move(scene)));

    const Clip *found = document.findClip(SceneId{1}, ClipId{7});
    REQUIRE(found != nullptr);
    CHECK(found->duration == FrameCount{30});
    CHECK(document.findClip(SceneId{1}, ClipId{8}) == nullptr);
    CHECK(document.findClip(SceneId{2}, ClipId{7}) == nullptr);
}

TEST_CASE("Document is a value: copies are independent") {
    Document original;
    Scene scene;
    scene.id = SceneId{1};
    REQUIRE(scene.clips.insert(makeClip(1, 0, 10)));
    REQUIRE(original.scenes.insert(std::move(scene)));

    Document copy = original;
    CHECK(copy == original);
    REQUIRE(copy.scenes.modify(SceneId{1}, [](Scene &s) { REQUIRE(s.clips.erase(ClipId{1})); }));
    CHECK_FALSE(copy == original);
    CHECK(original.findClip(SceneId{1}, ClipId{1}) != nullptr);
}

TEST_CASE("EffectInstance equality covers params and tracks") {
    EffectInstance lhs;
    lhs.effectId = "transform";
    lhs.params["x"] = 1.0;
    lhs.tracks["x"] = Track::constant(ParamValue{1.0});
    EffectInstance rhs = lhs;
    CHECK(lhs == rhs);
    rhs.tracks["x"].points.push_back(Keyframe{.frame = FrameIndex{10}, .value = ParamValue{2.0}, .interpolation = Interpolation::linear});
    CHECK_FALSE(lhs == rhs);
}
