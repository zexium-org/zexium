#include <zexium/ui/video_frame_provider.hpp>
#include <zexium/ui/video_frame_store.hpp>

namespace zexium::Core {

VideoFrameProvider::VideoFrameProvider(VideoFrameStore *store) : QQuickImageProvider(QQuickImageProvider::Image), m_store(store) {}

auto VideoFrameProvider::requestImage(const QString &id, QSize *size, const QSize &requestedSize) -> QImage {
    const int qIdx = id.indexOf('?');
    const QString key = (qIdx < 0) ? id : id.left(qIdx);

    if (key.isEmpty() || key == QLatin1String("-1") || key == QLatin1String("0")) {
        return QImage(requestedSize.isValid() ? requestedSize : QSize(1, 1), QImage::Format_ARGB32_Premultiplied);
    }

    const auto img = m_store->frame(key);
    if (size != nullptr) {
        *size = img.size();
    }
    return img;
}

} // namespace zexium::Core
