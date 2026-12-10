#pragma once
#include <string>
#include <zexium/core/identified_vector.hpp>
#include <zexium/core/scene.hpp>

namespace zexium::Core {

struct ProjectSettings {
    std::string name;
    int defaultSceneWidth = 1920;
    int defaultSceneHeight = 1080;
    double defaultFps = 60.0;
    int audioSampleRate = 48000;
    std::string colorSpace = "BT.709";
    bool highBitDepth = false;

    friend auto operator==(const ProjectSettings &, const ProjectSettings &) -> bool = default;
};

/// プロジェクト全体の値型表現。Qt、シングルトン、共有状態を持たない。
struct Document {
    ProjectSettings project;
    IdentifiedVector<SceneId, Scene> scenes;

    /// 非所有ポインタ。該当なしは nullptr。scenes の次の変更操作で無効になる。
    [[nodiscard]] auto findClip(SceneId sceneId, ClipId clipId) const -> const Clip * {
        const Scene *scene = scenes.find(sceneId);
        return scene == nullptr ? nullptr : scene->clips.find(clipId);
    }

    friend auto operator==(const Document &, const Document &) -> bool = default;
};

} // namespace zexium::Core
