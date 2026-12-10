#include <utility>
#include <zexium/ui/legacy/document_model.hpp>

namespace zexium::Core {

DocumentModel &DocumentModel::instance() {
    static DocumentModel inst;
    return inst;
}

void DocumentModel::clear() {
    m_document.scenes.clear();
    m_undoStack.clear();
    emit structureChanged();
}

void DocumentModel::setProjectSettings(ProjectSettings settings) { m_document.project = std::move(settings); }

bool DocumentModel::addScene(Scene scene) {
    if (!m_document.scenes.insert(std::move(scene)))
        return false;
    emit structureChanged();
    return true;
}

bool DocumentModel::removeScene(SceneId sceneId) {
    if (!m_document.scenes.erase(sceneId))
        return false;
    emit structureChanged();
    return true;
}

bool DocumentModel::updateSceneSettings(Scene settings) {
    const SceneId sceneId = settings.id;
    const bool updated = m_document.scenes.modify(sceneId, [&settings](Scene &scene) {
        settings.clips = std::move(scene.clips);
        scene = std::move(settings);
    });
    if (updated)
        emit structureChanged();
    return updated;
}

bool DocumentModel::setClips(SceneId sceneId, IdentifiedVector<ClipId, Clip> clips) {
    const bool updated = m_document.scenes.modify(sceneId, [&clips](Scene &scene) { scene.clips = std::move(clips); });
    if (updated)
        emit structureChanged();
    return updated;
}

bool DocumentModel::addClip(SceneId sceneId, Clip clip) {
    bool inserted = false;
    const bool found = m_document.scenes.modify(sceneId, [&clip, &inserted](Scene &scene) { inserted = scene.clips.insert(std::move(clip)); });
    if (!found || !inserted)
        return false;
    emit structureChanged();
    return true;
}

bool DocumentModel::removeClip(SceneId sceneId, ClipId clipId) {
    bool erased = false;
    const bool found = m_document.scenes.modify(sceneId, [clipId, &erased](Scene &scene) { erased = scene.clips.erase(clipId); });
    if (!found || !erased)
        return false;
    emit structureChanged();
    return true;
}

} // namespace zexium::Core
