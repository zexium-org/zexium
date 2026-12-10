#include <QMetaObject>
#include <utility>
#include <zexium/legacy/media_decoder.hpp>
#include <zexium/legacy/settings_manager.hpp>

namespace zexium::Core {

MediaDecoder::MediaDecoder(int clipId, QUrl source, QObject *parent) : QObject(parent), m_clipId(clipId), m_clipIdString(QString::number(clipId)), m_source(std::move(source)) {
    m_sampleRate = SettingsManager::instance().value(QStringLiteral("_runtime_projectSampleRate"), 48000).toInt();
}

void MediaDecoder::scheduleStart() { QMetaObject::invokeMethod(this, &MediaDecoder::startDecoding, Qt::QueuedConnection); }

} // namespace zexium::Core
