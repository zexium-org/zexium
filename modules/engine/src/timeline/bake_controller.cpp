#include <zexium/engine/timeline/bake_controller.hpp>
#include <zexium/core/document_model.hpp>
#include <zexium/core/settings_manager.hpp>
#include <zexium/engine/timeline/ecs.hpp>
#include <algorithm>
#include <bitset>

namespace zexium::Engine::Timeline {

BakeController::BakeController() { connect(&zexium::Core::DocumentModel::instance(), &zexium::Core::DocumentModel::structureChanged, this, &BakeController::onStructureChanged); }

BakeController &BakeController::instance() {
    static BakeController inst;
    return inst;
}

void BakeController::bake(int sceneId, int currentFrame) {
    const auto *scene = zexium::Core::DocumentModel::instance().findScene(sceneId);
    if (!scene)
        return;

    auto &sm = zexium::Core::SettingsManager::instance();
    const QString strategy = sm.value(QStringLiteral("bakeStrategy"), QStringLiteral("FullBake")).toString();
    const int prefetch = sm.value(QStringLiteral("onDemandPrefetchFrames"), 30).toInt();

    const bool isFullBake = (strategy == QStringLiteral("FullBake"));
    std::bitset<MAX_CLIP_ID> aliveFlags;

    for (const auto &clip : scene->clips) {
        if (clip.id < 0 || clip.id >= MAX_CLIP_ID)
            continue;

        bool shouldBake = false;
        if (isFullBake) {
            shouldBake = true;
        } else {
            const int start = clip.startFrame;
            const int end = clip.startFrame + clip.durationFrames;
            const int rangeStart = currentFrame - prefetch;
            const int rangeEnd = currentFrame + prefetch;
            if (start <= rangeEnd && end >= rangeStart) {
                shouldBake = true;
            }
        }

        if (shouldBake) {
            aliveFlags.set(static_cast<std::size_t>(clip.id));

            const double relTime = static_cast<double>(std::max(0, currentFrame - clip.startFrame));
            ECS::instance().updateClipState(clip.id, clip.layer, relTime, clip.startFrame, clip.durationFrames);

            if (clip.type == QStringLiteral("audio") || clip.type == QStringLiteral("video")) {
                ECS::instance().updateAudioClipState(clip.id, clip.startFrame, clip.durationFrames, 1.0f, 0.0f, false);
            }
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
