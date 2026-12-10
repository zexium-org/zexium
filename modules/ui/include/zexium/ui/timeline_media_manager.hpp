#pragma once
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QUrl>
#include <zexium/legacy/media_decoder.hpp>
#include <zexium/ui/timeline_types.hpp>

namespace zexium::Core {
class MediaDecoder;
class VideoDecoder;
class ImageDecoder;
class VideoFrameStore;
} // namespace zexium::Core
namespace zexium::Engine {
class AudioMixer;
}

namespace zexium::UI {
class TimelineController;

class TimelineMediaManager : public QObject {
    Q_OBJECT
  public:
    explicit TimelineMediaManager(TimelineController *controller, QObject *parent = nullptr);

    void setVideoFrameStore(zexium::Core::VideoFrameStore *store);
    void updateMediaDecoders();
    void onPlayingChanged();
    void onCurrentFrameChanged();
    void syncPlaybackSpeed();
    void updateAudioSampleRate();
    void requestVideoFrame(int clipId, int relFrame);
    void requestImageLoad(int clipId, const QString &path);

    zexium::Engine::AudioMixer *audioMixer() const { return m_audioMixer; }

    zexium::Core::MediaDecoder *decoderForClip(int clipId) const { return m_decoders.value(clipId, nullptr); }

  signals:
    void frameUpdated(int clipId);

  private:
    static QUrl getClipSourceUrl(const ClipData &clip);
    void updateVideoClipFrame(zexium::Core::VideoDecoder *vid, const ClipData *clip, int relFrame);
    int sceneIdForClip(int clipId) const;

    TimelineController *m_controller;
    QPointer<zexium::Engine::AudioMixer> m_audioMixer;
    zexium::Core::VideoFrameStore *m_videoFrameStore = nullptr;
    QHash<int, QPointer<zexium::Core::MediaDecoder>> m_decoders;
    QHash<int, QPointer<zexium::Core::ImageDecoder>> m_imageDecoders;
};
} // namespace zexium::UI
