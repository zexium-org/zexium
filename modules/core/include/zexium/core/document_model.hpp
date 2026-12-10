#pragma once
#include <QList>
#include <QObject>
#include <QString>
#include <QUndoStack>
#include <QVariantMap>
#include <map>
#include <memory>
#include <vector>

namespace zexium::Core {

struct Keyframe {
    int frame = 0;
    float value = 0.0f;
    QString interpolation = QStringLiteral("linear");

    float bzx1 = 0.33f;
    float bzy1 = 0.0f;
    float bzx2 = 0.66f;
    float bzy2 = 1.0f;

    QString expression;
};

struct Effect {
    QString id;
    bool enabled = true;
    QVariantMap params;
    std::map<QString, std::vector<Keyframe>> keyframes;
};

struct Clip {
    int id = -1;
    int sceneId = 0;
    QString type;
    int layer = 0;
    int startFrame = 0;
    int durationFrames = 0;

    QVariantMap params;
    std::vector<Effect> effects;
};

struct SceneSettings {
    int id = 0;
    QString name;
    int width = 1920;
    int height = 1080;
    double fps = 60.0;

    bool enableSnap = true;
    QString gridMode = QStringLiteral("Auto");
    std::vector<int> lockedLayers;
    std::vector<int> hiddenLayers;

    std::vector<Clip> clips;
};

struct ProjectSettings {
    QString name;
    int defaultSceneWidth = 1920;
    int defaultSceneHeight = 1080;
    double defaultFps = 60.0;
    int audioSampleRate = 48000;
    QString colorSpace = QStringLiteral("BT.709");
    bool highBitDepth = false;
};

class DocumentModel : public QObject {
    Q_OBJECT
  public:
    static DocumentModel &instance();

    void clear();

    const ProjectSettings &projectSettings() const { return m_projectSettings; }
    void setProjectSettings(const ProjectSettings &settings);

    const std::vector<SceneSettings> &scenes() const { return m_scenes; }
    const SceneSettings *findScene(int sceneId) const;
    void addScene(const SceneSettings &scene);
    void removeScene(int sceneId);

    void updateSceneSettings(const SceneSettings &settings);
    void setClips(int sceneId, std::vector<Clip> &&clips);

    const Clip *findClip(int sceneId, int clipId) const;
    void addClip(int sceneId, const Clip &clip);
    void removeClip(int sceneId, int clipId);

    QUndoStack *undoStack() { return &m_undoStack; }

  signals:
    void structureChanged();

  private:
    DocumentModel() = default;
    ~DocumentModel() override = default;

    DocumentModel(const DocumentModel &) = delete;
    DocumentModel &operator=(const DocumentModel &) = delete;

    ProjectSettings m_projectSettings;
    std::vector<SceneSettings> m_scenes;
    QUndoStack m_undoStack;
};

} // namespace zexium::Core
