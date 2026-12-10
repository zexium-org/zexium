#pragma once
#include <QObject>
#include <QUndoStack>
#include <zexium/core/document.hpp>

namespace zexium::Core {

/// 値型 Document を保持し、構造変更を通知する QObject ラッパー。
class DocumentModel : public QObject {
    Q_OBJECT
  public:
    static DocumentModel &instance();

    void clear();

    [[nodiscard]] const Document &document() const { return m_document; }
    [[nodiscard]] const ProjectSettings &projectSettings() const { return m_document.project; }
    void setProjectSettings(ProjectSettings settings);

    [[nodiscard]] const IdentifiedVector<SceneId, Scene> &scenes() const { return m_document.scenes; }
    /// 非所有ポインタ。該当なしは nullptr。次の構造変更で無効になる。
    [[nodiscard]] const Scene *findScene(SceneId sceneId) const { return m_document.scenes.find(sceneId); }
    [[nodiscard]] const Clip *findClip(SceneId sceneId, ClipId clipId) const { return m_document.findClip(sceneId, clipId); }

    /// ID が重複する場合は変更せず false。
    bool addScene(Scene scene);
    bool removeScene(SceneId sceneId);
    /// settings.id のシーンを settings で置換する。クリップは既存のものを維持する。該当なしは false。
    bool updateSceneSettings(Scene settings);
    bool setClips(SceneId sceneId, IdentifiedVector<ClipId, Clip> clips);
    /// シーンが無い、または clip.id が重複する場合は変更せず false。
    bool addClip(SceneId sceneId, Clip clip);
    bool removeClip(SceneId sceneId, ClipId clipId);

    QUndoStack *undoStack() { return &m_undoStack; }

  signals:
    void structureChanged();

  private:
    DocumentModel() = default;
    ~DocumentModel() override = default;

    DocumentModel(const DocumentModel &) = delete;
    DocumentModel &operator=(const DocumentModel &) = delete;

    Document m_document;
    QUndoStack m_undoStack;
};

} // namespace zexium::Core
