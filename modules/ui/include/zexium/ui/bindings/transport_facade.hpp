#pragma once
#include <zexium/features/transport/action.hpp>
#include <zexium/features/transport/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// 再生位置の射影と操作（旧 TransportService と同名のプロパティとメソッド）。TimelineController::transport として QML へ公開する。
/// 状態は TransportFeature が所有し、ここは投影と Action 送信のみ。
class TransportFacade : public StoreFacade {
    Q_OBJECT
    Q_PROPERTY(int currentFrame READ currentFrame WRITE setCurrentFrame NOTIFY currentFrameChanged)
    Q_PROPERTY(bool isPlaying READ isPlaying NOTIFY isPlayingChanged)
    Q_PROPERTY(double playbackSpeed READ playbackSpeed WRITE setPlaybackSpeed NOTIFY playbackSpeedChanged)
    Q_PROPERTY(double fps READ fps WRITE setFps NOTIFY fpsChanged)
    Q_PROPERTY(int totalFrames READ totalFrames WRITE setTotalFrames NOTIFY totalFramesChanged)

  public:
    using Store = Tca::ScopedStore<Features::Transport::State, Features::Transport::Action>;

    explicit TransportFacade(Store store, QObject *parent = nullptr);

    [[nodiscard]] auto currentFrame() const -> int { return m_store.state().currentFrame; }
    [[nodiscard]] auto isPlaying() const -> bool { return m_store.state().isPlaying; }
    [[nodiscard]] auto playbackSpeed() const -> double { return m_store.state().playbackSpeed; }
    [[nodiscard]] auto fps() const -> double { return m_store.state().fps; }
    [[nodiscard]] auto totalFrames() const -> int { return m_store.state().totalFrames; }

    void setCurrentFrame(int frame) const;
    void setPlaybackSpeed(double speed) const;
    void setFps(double fps) const;
    void setTotalFrames(int totalFrames) const;

    Q_INVOKABLE void setCurrentFrame_seek(int frame) const { setCurrentFrame(frame); }
    Q_INVOKABLE void togglePlay() const;
    Q_INVOKABLE void play() const;
    Q_INVOKABLE void pause() const;
    Q_INVOKABLE void beginScrub() const;
    Q_INVOKABLE void scrubTo(int frame) const;
    Q_INVOKABLE void endScrub() const;

  signals:
    void currentFrameChanged();
    void isPlayingChanged();
    void playbackSpeedChanged();
    void fpsChanged();
    void totalFramesChanged();

  private:
    Store m_store;
};

} // namespace zexium::UI
