#include <QQuickItem>
#include <QThread>
#include <memory>
#include <optional>
#include <zexium/engine/audio_mixer.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/legacy/video_encoder.hpp>
#include <zexium/ui/composite_renderer_item.hpp>
#include <zexium/ui/offscreen_compositor.hpp>
#include <zexium/ui/timeline_controller.hpp>
#include <zexium/ui/timeline_export_manager.hpp>

namespace zexium::UI {

namespace {

/// 1 フレーム分の描画入力。GUI スレッドで構築し、書き出しスレッドで消費する。
struct FrameInput {
    CompositeSnapshot snapshot;
    const Core::VideoFrameStore *store = nullptr;
};

/// GUI スレッドで transport を frame へ進める。
void advanceTo(TimelineController &controller, int frame) {
    QMetaObject::invokeMethod(&controller, [&controller, frame]() -> void { controller.transport()->setCurrentFrame(frame); }, Qt::BlockingQueuedConnection);
}

/// GUI スレッドで現在フレームの合成スナップショットを取得する。
auto captureFrame(TimelineController &controller, CompositeRendererItem &item) -> FrameInput {
    FrameInput input;
    QMetaObject::invokeMethod(
        &controller,
        [&item, &input]() -> void {
            input.snapshot = item.snapshot();
            input.store = item.frameStore();
        },
        Qt::BlockingQueuedConnection);
    return input;
}

auto renderItemOf(const TimelineController &controller) -> CompositeRendererItem * {
    const QQuickItem *view = controller.compositeView();
    return view != nullptr ? qobject_cast<CompositeRendererItem *>(view->property("renderItem").value<QObject *>()) : nullptr;
}

} // namespace

TimelineExportManager::TimelineExportManager(TimelineController *controller, QObject *parent) : QObject(parent), m_controller(controller) {}

TimelineExportManager::~TimelineExportManager() {
    if (m_exportThread) {
        m_cancelRequested = true;
        m_exportThread->wait();
    }
}

void TimelineExportManager::exportVideoAsync(const zexium::Core::VideoEncoder::Config &config) {
    if (m_exporting.load()) {
        return;
    }
    m_cancelRequested = false;

    m_exportThread = QThread::create([this, config]() -> void { runExport(config); });
    connect(m_exportThread, &QThread::finished, m_exportThread, &QObject::deleteLater);
    m_exportThread->start();
}

void TimelineExportManager::cancelExport() { m_cancelRequested = true; }

void TimelineExportManager::runExport(const zexium::Core::VideoEncoder::Config &config) {
    m_exporting = true;

    zexium::Core::VideoEncoder encoder;
    if (!encoder.open(config)) {
        emit exportFinished(false, tr("エンコーダーの初期化に失敗しました"));
        m_exporting = false;
        return;
    }
    const int sr = zexium::Core::SettingsManager::instance().value(QStringLiteral("defaultProjectSampleRate"), 48000).toInt();
    const int ch = zexium::Core::SettingsManager::instance().value(QStringLiteral("audioChannels"), 2).toInt();
    encoder.addAudioStream(sr, ch);

    const double fps = m_controller->project()->fps();
    const int startFrame = config.startFrame;
    const int endFrame = config.endFrame >= 0 ? config.endFrame : m_controller->timelineDuration();
    const int totalFrames = endFrame - startFrame;

    emit exportStarted(totalFrames);

    CompositeRendererItem *renderItem = renderItemOf(*m_controller);
    const std::unique_ptr<OffscreenCompositor> compositor = renderItem != nullptr ? OffscreenCompositor::create() : nullptr;
    if (!compositor) {
        encoder.close();
        emit exportFinished(false, tr("レンダリングエンジンの初期化に失敗しました"));
        m_exporting = false;
        return;
    }

    auto &exportSettings = zexium::Core::SettingsManager::instance();
    const auto settleMs = static_cast<unsigned long>(exportSettings.value(QStringLiteral("exportFrameSettleMs"), 33).toInt());
    const int progInterval = exportSettings.value(QStringLiteral("exportProgressInterval"), 5).toInt();

    for (int frame = startFrame; frame < endFrame; ++frame) {
        if (m_cancelRequested.load()) {
            encoder.close();
            emit exportFinished(false, tr("キャンセルされました"));
            m_exporting = false;
            return;
        }

        advanceTo(*m_controller, frame);
        QThread::msleep(settleMs);
        const FrameInput input = captureFrame(*m_controller, *renderItem);

        const std::optional<QImage> img = compositor->render(input.snapshot, input.store, QSize(config.width, config.height));
        if (!img) {
            encoder.close();
            emit exportFinished(false, tr("フレームの描画に失敗しました"));
            m_exporting = false;
            return;
        }
        encoder.pushFrame(*img, frame - startFrame);

        const int samplesNeeded = static_cast<int>(48000 / fps);
        auto audio = m_controller->mediaManager()->audioMixer()->mix(frame, fps, samplesNeeded);
        encoder.pushAudio(audio.data(), samplesNeeded);

        const int done = frame - startFrame + 1;
        if (done % progInterval == 0 || done == totalFrames) {
            emit exportProgressChanged(done * 100 / totalFrames, done, totalFrames);
        }
    }

    encoder.close();
    emit exportFinished(true, tr("書き出し完了"));
    m_exporting = false;
}

} // namespace zexium::UI
