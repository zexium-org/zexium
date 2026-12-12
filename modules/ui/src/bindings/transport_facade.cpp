#include <utility>
#include <zexium/ui/bindings/transport_facade.hpp>

namespace zexium::UI {

namespace Transport = Features::Transport;

TransportFacade::TransportFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)) {
    retain(m_store.observe([](const Transport::State &state) { return state.currentFrame; }, [this](int) { emit currentFrameChanged(); }));
    retain(m_store.observe([](const Transport::State &state) { return state.isPlaying; }, [this](bool) { emit isPlayingChanged(); }));
    retain(m_store.observe([](const Transport::State &state) { return state.playbackSpeed; }, [this](double) { emit playbackSpeedChanged(); }));
    retain(m_store.observe([](const Transport::State &state) { return state.fps; }, [this](double) { emit fpsChanged(); }));
    retain(m_store.observe([](const Transport::State &state) { return state.totalFrames; }, [this](int) { emit totalFramesChanged(); }));
}

void TransportFacade::setCurrentFrame(int frame) const { m_store.send(Transport::Action{Transport::SeekRequested{frame}}); }
void TransportFacade::setPlaybackSpeed(double speed) const { m_store.send(Transport::Action{Transport::PlaybackSpeedChanged{speed}}); }
void TransportFacade::setFps(double fps) const { m_store.send(Transport::Action{Transport::FpsChanged{fps}}); }
void TransportFacade::setTotalFrames(int totalFrames) const { m_store.send(Transport::Action{Transport::TotalFramesChanged{totalFrames}}); }
void TransportFacade::togglePlay() const { m_store.send(Transport::Action{Transport::PlayToggleTapped{}}); }
void TransportFacade::play() const { m_store.send(Transport::Action{Transport::PlayRequested{}}); }
void TransportFacade::pause() const { m_store.send(Transport::Action{Transport::PauseRequested{}}); }
void TransportFacade::beginScrub() const { m_store.send(Transport::Action{Transport::ScrubBegan{}}); }
void TransportFacade::scrubTo(int frame) const { m_store.send(Transport::Action{Transport::ScrubMoved{frame}}); }
void TransportFacade::endScrub() const { m_store.send(Transport::Action{Transport::ScrubEnded{}}); }

} // namespace zexium::UI
