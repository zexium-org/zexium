#pragma once
#include <zexium/ui/composite_snapshot.hpp>
#include <zexium/ui/video_frame_store.hpp>
#include <QPointer>
#include <QQuickRhiItem>
#include <QVariantList>
#include <QVariantMap>
#include <QtQmlIntegration>
#include <memory>

namespace zexium::UI {

class CompositeRendererItem : public QQuickRhiItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantList clipModel READ clipModel WRITE setClipModel NOTIFY clipModelChanged FINAL)
    Q_PROPERTY(QVariantMap layerStates READ layerStates WRITE setLayerStates NOTIFY layerStatesChanged FINAL)
    Q_PROPERTY(int sceneId READ sceneId WRITE setSceneId NOTIFY sceneIdChanged FINAL)
    Q_PROPERTY(int projectWidth READ projectWidth WRITE setProjectWidth NOTIFY projectWidthChanged FINAL)
    Q_PROPERTY(int projectHeight READ projectHeight WRITE setProjectHeight NOTIFY projectHeightChanged FINAL)
    Q_PROPERTY(int currentFrame READ currentFrame WRITE setCurrentFrame NOTIFY currentFrameChanged FINAL)
    Q_PROPERTY(double fps READ fps WRITE setFps NOTIFY fpsChanged FINAL)
    Q_PROPERTY(QObject *frameStore READ frameStoreObject WRITE setFrameStore NOTIFY frameStoreChanged FINAL)

  public:
    explicit CompositeRendererItem(QQuickItem *parent = nullptr);
    ~CompositeRendererItem() override;

    [[nodiscard]] auto createRenderer() -> QQuickRhiItemRenderer * override;

    [[nodiscard]] auto clipModel() const -> const QVariantList & { return m_clipModel; }
    [[nodiscard]] auto layerStates() const -> const QVariantMap & { return m_layerStates; }
    [[nodiscard]] auto sceneId() const -> int { return m_sceneId; }
    [[nodiscard]] auto projectWidth() const -> int { return m_projectWidth; }
    [[nodiscard]] auto projectHeight() const -> int { return m_projectHeight; }
    [[nodiscard]] auto currentFrame() const -> int { return m_currentFrame; }
    [[nodiscard]] auto fps() const -> double { return m_fps; }

    void setClipModel(const QVariantList &clips);
    void setLayerStates(const QVariantMap &states);
    void setSceneId(int sceneId);
    void setProjectWidth(int width);
    void setProjectHeight(int height);
    void setCurrentFrame(int frame);
    void setFps(double fps);
    void setFrameStore(QObject *store);

    [[nodiscard]] auto frameStoreObject() const -> QObject *;
    /// レンダラの synchronize() 中（GUI スレッド停止中）にのみ参照する。
    [[nodiscard]] auto frameStore() const -> const Core::VideoFrameStore * { return m_frameStore.data(); }

    /// 最新スナップショットを返す。変更がある場合のみ再構築する。レンダラの synchronize() 中（GUI スレッド停止中）にのみ呼ぶ。
    [[nodiscard]] auto snapshot() -> const CompositeSnapshot &;
    [[nodiscard]] auto revision() const -> quint64 { return m_revision; }

  signals:
    void clipModelChanged();
    void layerStatesChanged();
    void sceneIdChanged();
    void projectWidthChanged();
    void projectHeightChanged();
    void currentFrameChanged();
    void fpsChanged();
    void frameStoreChanged();

  private:
    template <typename T> auto assign(T &member, const T &value) -> bool {
        if (member == value) {
            return false;
        }
        member = value;
        markDirty();
        return true;
    }

    void markDirty();
    void rewireEffectSignals();

    QVariantList m_clipModel;
    QVariantMap m_layerStates;
    int m_sceneId = -1;
    int m_projectWidth = 1920;
    int m_projectHeight = 1080;
    int m_currentFrame = 0;
    double m_fps = 60.0;
    QPointer<Core::VideoFrameStore> m_frameStore;

    CompositeSnapshot m_snapshot;
    quint64 m_revision = 0;
    bool m_dirty = true;
    std::unique_ptr<QObject> m_effectScope;
};

} // namespace zexium::UI
