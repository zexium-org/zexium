#include <algorithm>
#include <bitset>
#include <zexium/engine/timeline/bake_controller.hpp>
#include <zexium/engine/timeline/ecs.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/ui/legacy/document_model.hpp>

namespace zexium::Engine::Timeline {

BakeController::BakeController() { connect(&zexium::Core::DocumentModel::instance(), &zexium::Core::DocumentModel::structureChanged, this, &BakeController::onStructureChanged); }

BakeController &BakeController::instance() {
    static BakeController inst;
    return inst;
}

void BakeController::bake(int sceneId, int currentFrame) {
    const auto *scene = zexium::Core::DocumentModel::instance().findScene(zexium::Core::SceneId{sceneId});
    if (!scene)
        return;

    auto &sm = zexium::Core::SettingsManager::instance();
    const QString strategy = sm.value(QStringLiteral("bakeStrategy"), QStringLiteral("FullBake")).toString();
    const int prefetch = sm.value(QStringLiteral("onDemandPrefetchFrames"), 30).toInt();

    const bool isFullBake = (strategy == QStringLiteral("FullBake"));
    std::bitset<MAX_CLIP_ID> aliveFlags;

    for (const auto &clip : scene->clips) {
        const int clipId = clip.id.value();
        if (clipId < 0 || clipId >= MAX_CLIP_ID)
            continue;

        const int start = clip.start.value();
        const int duration = clip.duration.value();
        const int end = start + duration;
        const bool shouldBake = isFullBake || (start <= currentFrame + prefetch && end >= currentFrame - prefetch);
        if (!shouldBake)
            continue;

        aliveFlags.set(static_cast<std::size_t>(clipId));

        const double relTime = static_cast<double>(std::max(0, currentFrame - start));
        ECS::instance().updateClipState(clipId, clip.layer.value(), relTime, start, duration);

        if (clip.type == "audio" || clip.type == "video") {
            ECS::instance().updateAudioClipState(clipId, start, duration, 1.0f, 0.0f, false);
        }
    }

    ECS::instance().syncClipIds(aliveFlags);
    ECS::instance().commit();

    m_lastSceneId = sceneId;
    m_lastFrame = currentFrame;
}

void BakeController::triggerRebake() {
    if (m_lastSceneId != -1) {
        bake(m_lastSceneId, m_lastFrame != -1 ? m_lastFrame : 0);
    }
}

void BakeController::onStructureChanged() { triggerRebake(); }

} // namespace zexium::Engine::Timeline
