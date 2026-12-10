#pragma once
#include <QFuture>
#include <QUrl>
#include <QVideoFrame>
#include <zexium/legacy/media_decoder.hpp>

namespace zexium::Core {

class VideoFrameStore;

class ImageDecoder : public MediaDecoder {
    Q_OBJECT
  public:
    explicit ImageDecoder(int clipId, const QUrl &source, VideoFrameStore *store, QObject *parent = nullptr);
    ~ImageDecoder() override;

    void seek(qint64 ms) override;
    void setPlaying(bool playing) override;
    void startDecoding() override;

    void load();

  signals:

  private:
    void decodeImage(const QString &path);

    VideoFrameStore *m_store;
    QVideoFrame m_cachedVideoFrame;
    QImage m_cachedImage;
    QFuture<void> m_future;
};

} // namespace zexium::Core
