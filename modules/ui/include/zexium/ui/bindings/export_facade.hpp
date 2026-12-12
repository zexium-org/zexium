#pragma once
#include <QString>
#include <QVariantMap>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// 動画書き出しの射影と操作。QML のコンテキストプロパティ ExportFacade（旧 TimelineController の書き出し API を置換）。
/// 書き出し対象は、構築時に渡す EncoderClient が決める（現在のタイムライン）。
class ExportFacade : public StoreFacade {
    Q_OBJECT
    Q_PROPERTY(bool isExporting READ isExporting NOTIFY isExportingChanged)

  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    explicit ExportFacade(Store store, QObject *parent = nullptr);

    [[nodiscard]] auto isExporting() const -> bool { return m_store.state().exportVideo.isExporting; }

    /// config のキー: width、height、fps_num、fps_den、bitrate、crf、codecName、audioCodecName、audioBitrate、outputUrl、startFrame、endFrame。
    Q_INVOKABLE void exportVideoAsync(const QVariantMap &config) const;
    Q_INVOKABLE void cancelExport() const;

  signals:
    void isExportingChanged();
    void exportStarted(int totalFrames);
    void exportProgressChanged(int progress, int currentFrame, int totalFrames);
    void exportFinished(bool success, const QString &message);

  private:
    Store m_store;
};

} // namespace zexium::UI
