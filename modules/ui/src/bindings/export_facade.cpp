#include <QCoreApplication>
#include <optional>
#include <utility>
#include <zexium/ui/bindings/export_facade.hpp>

namespace zexium::UI {

namespace App = Features::App;
namespace ExportVideo = Features::ExportVideo;
using Clients::ExportError;

namespace {

/// 文言の翻訳コンテキストは旧 TimelineExportManager のものを引き継ぐ（既存の翻訳を保つ）。
[[nodiscard]] auto translated(const char *source) -> QString { return QCoreApplication::translate("zexium::UI::TimelineExportManager", source); }

[[nodiscard]] auto messageOf(const ExportVideo::Outcome &outcome) -> QString {
    using Kind = ExportVideo::Outcome::Kind;
    if (outcome.kind == Kind::succeeded)
        return translated("書き出し完了");
    if (outcome.kind == Kind::cancelled)
        return translated("キャンセルされました");
    switch (outcome.failure.value_or(ExportError::Kind::frameRenderFailed)) {
    case ExportError::Kind::encoderInitFailed:
        return translated("エンコーダーの初期化に失敗しました");
    case ExportError::Kind::rendererInitFailed:
        return translated("レンダリングエンジンの初期化に失敗しました");
    case ExportError::Kind::frameRenderFailed:
    case ExportError::Kind::cancelled:
        break;
    }
    return translated("フレームの描画に失敗しました");
}

[[nodiscard]] auto requestOf(const QVariantMap &config) -> Clients::ExportRequest {
    return Clients::ExportRequest{.width = config.value(QStringLiteral("width"), 1920).toInt(),
                                  .height = config.value(QStringLiteral("height"), 1080).toInt(),
                                  .fpsNumerator = config.value(QStringLiteral("fps_num"), 60000).toInt(),
                                  .fpsDenominator = config.value(QStringLiteral("fps_den"), 1000).toInt(),
                                  .bitrate = config.value(QStringLiteral("bitrate"), 15'000'000).toLongLong(),
                                  .crf = config.value(QStringLiteral("crf"), -1).toInt(),
                                  .codec = config.value(QStringLiteral("codecName"), QStringLiteral("h264_vaapi")).toString().toStdString(),
                                  .audioCodec = config.value(QStringLiteral("audioCodecName"), QStringLiteral("aac")).toString().toStdString(),
                                  .audioBitrate = config.value(QStringLiteral("audioBitrate"), 192'000).toLongLong(),
                                  .outputUrl = config.value(QStringLiteral("outputUrl")).toString().toStdString(),
                                  .startFrame = config.value(QStringLiteral("startFrame"), 0).toInt(),
                                  .endFrame = config.value(QStringLiteral("endFrame"), -1).toInt()};
}

} // namespace

ExportFacade::ExportFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)) {
    retain(m_store.observe([](const App::State &state) { return state.exportVideo.isExporting; }, [this](bool) { emit isExportingChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.exportVideo.totalFrames; },
                           [this](int total) {
                               if (total > 0)
                                   emit exportStarted(total);
                           }));
    retain(m_store.observe([](const App::State &state) { return state.exportVideo.doneFrames; },
                           [this](int done) {
                               const int total = m_store.state().exportVideo.totalFrames;
                               if (total > 0)
                                   emit exportProgressChanged(done * 100 / total, done, total);
                           }));
    retain(m_store.observe([](const App::State &state) { return state.exportVideo.outcome; },
                           [this](const std::optional<ExportVideo::Outcome> &outcome) {
                               if (outcome)
                                   emit exportFinished(outcome->kind == ExportVideo::Outcome::Kind::succeeded, messageOf(*outcome));
                           }));
}

void ExportFacade::exportVideoAsync(const QVariantMap &config) const { m_store.send(App::Action{ExportVideo::Action{ExportVideo::ExportTapped{requestOf(config)}}}); }

void ExportFacade::cancelExport() const { m_store.send(App::Action{ExportVideo::Action{ExportVideo::CancelTapped{}}}); }

} // namespace zexium::UI
