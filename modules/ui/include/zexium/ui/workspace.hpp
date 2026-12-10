#pragma once
#include <QList>
#include <QObject>
#include <QVariantList>
#include <zexium/ui/timeline_controller.hpp>
#include <zexium/ui/video_frame_store.hpp>

namespace zexium::UI {

class Workspace : public QObject {
    Q_OBJECT
    Q_PROPERTY(int currentIndex READ currentIndex WRITE setCurrentIndex NOTIFY currentIndexChanged)
    Q_PROPERTY(zexium::UI::TimelineController *currentTimeline READ currentTimeline NOTIFY currentTimelineChanged)
    Q_PROPERTY(QVariantList tabs READ tabs NOTIFY tabsChanged)

  public:
    explicit Workspace(QObject *parent = nullptr);

    void setVideoFrameStore(zexium::Core::VideoFrameStore *store);
    zexium::Core::VideoFrameStore *videoFrameStore() const { return m_videoFrameStore; }

    int currentIndex() const { return m_currentIndex; }
    void setCurrentIndex(int index);

    TimelineController *currentTimeline() const;

    QVariantList tabs() const;

    Q_INVOKABLE void newProject();
    Q_INVOKABLE void closeProject(int index);
    Q_INVOKABLE void loadProject(const QString &fileUrl);

  signals:
    void currentIndexChanged();
    void currentTimelineChanged();
    void tabsChanged();

  private slots:
    void onTabStateChanged();

  private:
    QList<TimelineController *> m_timelines;
    int m_currentIndex = -1;
    int m_untitledCounter = 1;
    zexium::Core::VideoFrameStore *m_videoFrameStore = nullptr;
};

} // namespace zexium::UI
