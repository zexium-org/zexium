#include <algorithm>
#include <cmath>
#include <zexium/engine/audio_mixer.hpp>
#include <zexium/legacy/audio_decoder.hpp>
#include <zexium/legacy/effect_registry.hpp>
#include <zexium/legacy/media_decoder.hpp>
#include <zexium/ui/image_decoder.hpp>
#include <zexium/ui/timeline_controller.hpp>
#include <zexium/ui/timeline_media_manager.hpp>
#include <zexium/ui/video_decoder.hpp>
#include <zexium/ui/video_frame_store.hpp>

namespace zexium::UI {

TimelineMediaManager::TimelineMediaManager(TimelineController *controller, QObject *parent) : QObject(parent), m_controller(controller), m_audioMixer(new zexium::Engine::AudioMixer(this)) {}

void TimelineMediaManager::setVideoFrameStore(zexium::Core::VideoFrameStore *store) {
    m_videoFrameStore = store;
    updateMediaDecoders();
}

void TimelineMediaManager::onPlayingChanged() {
    bool playing = m_controller->transport()->isPlaying();
    for (const auto &decoder : std::as_const(m_decoders)) {
        if (!decoder) {
            continue;
        }
        decoder->setPlaying(playing);
    }
}

void TimelineMediaManager::onCurrentFrameChanged() {

    int nextFrame = m_controller->transport()->currentFrame();
    double fps = m_controller->project()->fps();
    if (m_controller->transport()->isPlaying()) {
        int sampleRate = m_controller->project()->sampleRate();
        m_audioMixer->processFrame(nextFrame, fps, static_cast<int>(std::round(static_cast<double>(sampleRate) / fps)));
    }

    for (auto it = m_decoders.begin(); it != m_decoders.end(); ++it) {
        const auto *clip = m_controller->timeline()->findClipById(it.key());
        if ((clip == nullptr) || nextFrame < clip->startFrame || nextFrame >= clip->startFrame + clip->durationFrames) {
            continue;
        }

        if (auto *vid = qobject_cast<zexium::Core::VideoDecoder *>(it.value())) {
            updateVideoClipFrame(vid, clip, nextFrame - clip->startFrame);
        }

        if (auto *img = qobject_cast<zexium::Core::ImageDecoder *>(it.value())) {
            img->seek(0);
        }

        if (auto *aud = qobject_cast<zexium::Core::AudioDecoder *>(it.value())) {
            const int relFrame = nextFrame - clip->startFrame;
            const double relTime = static_cast<double>(relFrame) / fps;
            double audioTime = 0.0;

            for (const auto *eff : clip->effects) {
                if (eff->id() != QStringLiteral("audio")) {
                    continue;
                }

                const QString playMode = eff->params().value(QStringLiteral("playMode"), "開始時間＋再生速度").toString();

                if (playMode == QStringLiteral("時間直接指定")) {
                    audioTime = eff->evaluatedParam(QStringLiteral("directTime"), relFrame, fps).toDouble();
                } else {
                    const double startTime = eff->params().value(QStringLiteral("startTime"), 0.0).toDouble();
                    const double speed = eff->params().value(QStringLiteral("speed"), 100.0).toDouble();
                    audioTime = (relTime * (speed / 100.0)) + startTime;
                }
                break;
            }
            aud->seek(static_cast<qint64>(audioTime * 1000.0));
        }
    }
}

void TimelineMediaManager::syncPlaybackSpeed() {
    double speed = m_controller->transport()->playbackSpeed();
    for (const auto &decoder : std::as_const(m_decoders)) {
        if (!decoder) {
            continue;
        }
        decoder->setPlaybackRate(speed);
    }
    if (m_audioMixer) {
        m_audioMixer->setPlaybackSpeed(speed);
    }
}

void TimelineMediaManager::updateAudioSampleRate() {
    int rate = m_controller->project()->sampleRate();
    if (m_audioMixer) {
        m_audioMixer->setSampleRate(rate);
    }
    for (const auto &decoder : std::as_const(m_decoders)) {
        if (!decoder) {
            continue;
        }
        decoder->setSampleRate(rate);
    }
}

auto TimelineMediaManager::getClipSourceUrl(const ClipData &clip) -> QUrl {
    const EffectModel *effModel = nullptr;
    for (const auto *eff : std::as_const(clip.effects)) {
        if (eff->id() == clip.type) {
            effModel = eff;
            break;
        }
    }
    if (effModel == nullptr) {
        return {};
    }
    QString path = effModel->params().value(clip.type == QStringLiteral("audio") ? QLatin1String("source") : QLatin1String("path")).toString();
    return QUrl::fromLocalFile(path);
}

void TimelineMediaManager::updateMediaDecoders() {
    const auto &scenes = m_controller->timeline()->getAllScenes();
    QSet<int> currentClipIds;
    QHash<int, int> clipToScene;

    for (const auto &scene : std::as_const(scenes)) {
        for (const auto &clip : std::as_const(scene.clips)) {
            if (clip.type != "video" && clip.type != "audio" && clip.type != QStringLiteral("image")) {
                continue;
            }

            currentClipIds.insert(clip.id);
            clipToScene.insert(clip.id, scene.id);

            QUrl sourceUrl = getClipSourceUrl(clip);
            if (!sourceUrl.isValid() || sourceUrl.isEmpty()) {
                auto it = m_decoders.find(clip.id);
                if (it != m_decoders.end()) {
                    auto decoder = it.value();
                    if (qobject_cast<zexium::Core::AudioDecoder *>(decoder) != nullptr) {
                        m_audioMixer->unregisterDecoder(clip.id);
                    }
                    if (decoder) {
                        decoder->deleteLater();
                    }
                    m_decoders.erase(it);
                }
                continue;
            }

            auto itExisting = m_decoders.find(clip.id);
            if (itExisting != m_decoders.end()) {
                zexium::Core::MediaDecoder *existingDecoder = itExisting.value();
                if (existingDecoder != nullptr) {
                    if (existingDecoder->source() != sourceUrl) {
                        if (qobject_cast<zexium::Core::AudioDecoder *>(existingDecoder) != nullptr) {
                            m_audioMixer->unregisterDecoder(clip.id);
                        }
                        existingDecoder->deleteLater();
                        m_decoders.erase(itExisting);
                    } else {
                        continue;
                    }
                } else {
                    m_decoders.erase(itExisting);
                }
            }

            zexium::Core::MediaDecoder *decoder = nullptr;
            if (clip.type == QStringLiteral("video")) {
                if (m_videoFrameStore == nullptr) {
                    continue;
                }
                decoder = new zexium::Core::VideoDecoder(clip.id, sourceUrl, m_videoFrameStore, this);
            } else if (clip.type == QStringLiteral("image")) {
                if (m_videoFrameStore == nullptr) {
                    continue;
                }
                decoder = new zexium::Core::ImageDecoder(clip.id, sourceUrl, m_videoFrameStore, this);
            } else if (clip.type == QStringLiteral("audio")) {
                decoder = new zexium::Core::AudioDecoder(clip.id, sourceUrl, this);
                if (auto *audioDecoder = qobject_cast<zexium::Core::AudioDecoder *>(decoder)) {
                    m_audioMixer->registerDecoder(clip.id, audioDecoder);
                }
            }

            if (decoder != nullptr) {
                m_decoders.insert(clip.id, decoder);
                int cid = clip.id;
                connect(decoder, &zexium::Core::MediaDecoder::ready, this, [this, cid]() -> void { emit frameUpdated(cid); });

                if (auto *vid = qobject_cast<zexium::Core::VideoDecoder *>(decoder)) {
                    connect(decoder, &zexium::Core::MediaDecoder::frameReady, this, [this, cid](int) -> void { emit frameUpdated(cid); });
                    connect(vid, &zexium::Core::VideoDecoder::videoMetaReady, this, [this, cid](int totalFrameCount, double sourceFps) -> void {
                        const auto *clip = m_controller->timeline()->findClipById(cid);
                        if (!clip || clip->type != QStringLiteral("video")) {
                            return;
                        }

                        int startVideoFrame = 0;
                        double speed = 100.0;
                        for (const auto *eff : clip->effects) {
                            if (eff->id() != QStringLiteral("video")) {
                                continue;
                            }
                            const QString playMode = eff->params().value(QStringLiteral("playMode"), "開始フレーム＋再生速度").toString();
                            if (playMode == QStringLiteral("フレーム直接指定")) {
                                return;
                            }
                            startVideoFrame = eff->params().value(QStringLiteral("startFrame"), 0).toInt();
                            speed = eff->params().value(QStringLiteral("speed"), 100.0).toDouble();
                            break;
                        }

                        if (speed <= 0.0 || sourceFps <= 0.0) {
                            return;
                        }

                        const int projectFps = static_cast<int>(m_controller->project()->fps());
                        const double startSec = static_cast<double>(startVideoFrame) / sourceFps;
                        const double remainingSec = (static_cast<double>(totalFrameCount) / sourceFps) - startSec;
                        if (remainingSec <= 0.0) {
                            return;
                        }

                        const int maxDuration = static_cast<int>(remainingSec / (speed / 100.0) * projectFps);
                        if (maxDuration > 0 && clip->durationFrames > maxDuration) {
                            m_controller->updateClip(clip->id, clip->layer, clip->startFrame, maxDuration);
                        }
                    });
                }
                decoder->scheduleStart();
            }
        }
    }

    for (auto it = m_decoders.begin(); it != m_decoders.end();) {
        if (!currentClipIds.contains(it.key())) {
            if (qobject_cast<zexium::Core::AudioDecoder *>(it.value()) != nullptr) {
                m_audioMixer->unregisterDecoder(it.key());
            }
            if (m_videoFrameStore != nullptr) {
                m_videoFrameStore->invalidateFrame(QString::number(it.key()));
            }
            if (it.value()) {
                it.value()->deleteLater();
            }
            it = m_decoders.erase(it);
        } else {
            ++it;
        }
    }
}

void TimelineMediaManager::updateVideoClipFrame(zexium::Core::VideoDecoder *vid, const ClipData *clip, int relFrame) {
    if ((vid == nullptr) || (clip == nullptr) || (m_controller == nullptr) || (m_controller->project() == nullptr)) {
        return;
    }

    relFrame = std::max(relFrame, 0);
    const double fps = [&]() -> double {
        const double f = m_controller->project()->fps();
        return f > 0.0 ? f : 30.0;
    }();
    const double relTime = static_cast<double>(relFrame) / fps;

    for (const auto *eff : clip->effects) {
        if ((eff == nullptr) || eff->id() != QStringLiteral("video")) {
            continue;
        }

        const QString playMode = eff->params().value(QStringLiteral("playMode"), "開始フレーム＋再生速度").toString();

        if (playMode == QStringLiteral("フレーム直接指定")) {
            const int absFrame = eff->evaluatedParam(QStringLiteral("directFrame"), relFrame, fps).toInt();
            vid->seekToFrame(absFrame, vid->sourceFps());
        } else {
            const int startFrame = eff->evaluatedParam(QStringLiteral("startFrame"), 0, fps).toInt();
            const double speed = eff->evaluatedParam(QStringLiteral("speed"), 100, fps).toDouble();

            double vfps = vid->sourceFps();
            if (vfps <= 0.0) {
                vfps = fps;
            }

            const double startSec = static_cast<double>(startFrame) / vfps;
            const double targetSec = startSec + (relTime * (speed / 100.0));
            vid->seekToTime(targetSec);
        }
        return;
    }
}

auto TimelineMediaManager::sceneIdForClip(int clipId) const -> int {
    for (const auto &scene : m_controller->timeline()->getAllScenes()) {
        for (const auto &clip : std::as_const(scene.clips)) {
            if (clip.id == clipId) {
                return scene.id;
            }
        }
    }
    return -1;
}

void TimelineMediaManager::requestVideoFrame(int clipId, int relFrame) {
    if ((m_controller == nullptr) || (m_controller->timeline() == nullptr)) {
        return;
    }

    const ClipData *targetClip = m_controller->timeline()->findClipById(clipId);
    if (targetClip == nullptr) {
        return;
    }

    auto *vid = qobject_cast<zexium::Core::VideoDecoder *>(decoderForClip(clipId));
    if (vid == nullptr) {
        return;
    }

    updateVideoClipFrame(vid, targetClip, relFrame);
}

void TimelineMediaManager::requestImageLoad(int clipId, const QString &path) {
    if ((m_videoFrameStore == nullptr) || path.isEmpty() || clipId <= 0) {
        return;
    }

    const QUrl url = QUrl::fromLocalFile(path);

    if (auto it = m_imageDecoders.find(clipId); it != m_imageDecoders.end()) {
        auto existing = it.value();
        if (existing && existing->source() == url) {
            return;
        }
    }

    auto *decoder = new zexium::Core::ImageDecoder(clipId, url, m_videoFrameStore, this);
    connect(decoder, &zexium::Core::MediaDecoder::ready, this, [this, clipId]() -> void { emit frameUpdated(clipId); });
    m_imageDecoders.insert(clipId, decoder);
    decoder->load();
}

} // namespace zexium::UI
