#pragma once
#include <QObject>

namespace AviQtl::Engine::Timeline {

class BakeController : public QObject {
    Q_OBJECT
  public:
    static BakeController &instance();

    void bake(int sceneId, int currentFrame);

    void triggerRebake();

  private slots:
    void onStructureChanged();

  private:
    BakeController();
    ~BakeController() override = default;

    BakeController(const BakeController &) = delete;
    BakeController &operator=(const BakeController &) = delete;

    int m_lastSceneId = -1;
    int m_lastFrame = -1;
};

} // namespace AviQtl::Engine::Timeline
