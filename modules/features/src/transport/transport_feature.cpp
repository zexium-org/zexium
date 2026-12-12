#include <chrono>
#include <cmath>
#include <utility>
#include <variant>
#include <zexium/clients/playback_clock.hpp>
#include <zexium/features/transport/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::Transport {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;

enum class CancelId { playback };

constexpr std::chrono::nanoseconds kTickPeriod = std::chrono::milliseconds{4};
constexpr double kEpsilon = 0.001;

/// 再生クロックを新しい区間として開始する。実行中の区間は取り消す（起点フレームの再設定に使う）。
[[nodiscard]] auto startClock(const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([clock = dependencies.get<Clients::PlaybackClock>()](Tca::Send<Action> send) {
                clock.run(kTickPeriod, [&send] { return send.cancelled(); }, [&send](Clients::PlaybackClock::Duration elapsed) { send(Action{PlaybackTicked{elapsed}}); });
            })
        .cancellable(CancelId::playback, true);
}

/// 再生中なら起点を現在フレームへ置き直してクロックを再開する。停止中は何もしない。
[[nodiscard]] auto rebase(State &state, const Tca::Dependencies &dependencies) -> Effect {
    if (!state.isPlaying)
        return Effect::none();
    state.playStartFrame = state.currentFrame;
    return startClock(dependencies);
}

[[nodiscard]] auto play(State &state, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isPlaying)
        return Effect::none();
    state.isPlaying = true;
    state.playStartFrame = state.currentFrame;
    return startClock(dependencies);
}

[[nodiscard]] auto pause(State &state) -> Effect {
    if (!state.isPlaying)
        return Effect::none();
    state.isPlaying = false;
    return Effect::cancel(CancelId::playback);
}

[[nodiscard]] auto seek(State &state, int frame, const Tca::Dependencies &dependencies) -> Effect {
    state.currentFrame = frame;
    return rebase(state, dependencies);
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](const PlayRequested &) -> Effect { return play(state, dependencies); },
                          [&](const PauseRequested &) -> Effect { return pause(state); },
                          [&](const PlayToggleTapped &) -> Effect { return state.isPlaying ? pause(state) : play(state, dependencies); },
                          [&](const SeekRequested &seekRequested) -> Effect { return seek(state, seekRequested.frame, dependencies); },
                          [&](const ScrubBegan &) -> Effect {
                              state.resumeAfterScrub = state.isPlaying;
                              state.lastScrubFrame = -1;
                              return pause(state);
                          },
                          [&](const ScrubMoved &moved) -> Effect {
                              if (moved.frame == state.lastScrubFrame)
                                  return Effect::none();
                              state.lastScrubFrame = moved.frame;
                              return seek(state, moved.frame, dependencies);
                          },
                          [&](const ScrubEnded &) -> Effect {
                              state.lastScrubFrame = -1;
                              const bool resume = std::exchange(state.resumeAfterScrub, false);
                              return resume ? play(state, dependencies) : Effect::none();
                          },
                          [&](const PlaybackSpeedChanged &changed) -> Effect {
                              if (std::abs(state.playbackSpeed - changed.speed) < kEpsilon)
                                  return Effect::none();
                              state.playbackSpeed = changed.speed;
                              return rebase(state, dependencies);
                          },
                          [&](const FpsChanged &changed) -> Effect {
                              if (std::abs(state.fps - changed.fps) < kEpsilon)
                                  return Effect::none();
                              state.fps = changed.fps;
                              return rebase(state, dependencies);
                          },
                          [&](const TotalFramesChanged &changed) -> Effect {
                              state.totalFrames = changed.totalFrames;
                              return Effect::none();
                          },
                          [&](const PlaybackTicked &ticked) -> Effect {
                              if (!state.isPlaying || state.fps <= 0.0)
                                  return Effect::none();
                              const double seconds = std::chrono::duration<double>(ticked.elapsed).count();
                              state.currentFrame = state.playStartFrame + static_cast<int>(seconds * state.fps * state.playbackSpeed);
                              return Effect::none();
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::Transport
