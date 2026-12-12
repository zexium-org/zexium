#pragma once
#include <chrono>
#include <variant>

namespace zexium::Features::Transport {

struct PlayRequested {
    friend auto operator==(const PlayRequested &, const PlayRequested &) -> bool = default;
};
struct PauseRequested {
    friend auto operator==(const PauseRequested &, const PauseRequested &) -> bool = default;
};
struct PlayToggleTapped {
    friend auto operator==(const PlayToggleTapped &, const PlayToggleTapped &) -> bool = default;
};
struct SeekRequested {
    int frame = 0;
    friend auto operator==(const SeekRequested &, const SeekRequested &) -> bool = default;
};
struct ScrubBegan {
    friend auto operator==(const ScrubBegan &, const ScrubBegan &) -> bool = default;
};
struct ScrubMoved {
    int frame = 0;
    friend auto operator==(const ScrubMoved &, const ScrubMoved &) -> bool = default;
};
struct ScrubEnded {
    friend auto operator==(const ScrubEnded &, const ScrubEnded &) -> bool = default;
};
struct PlaybackSpeedChanged {
    double speed = 1.0;
    friend auto operator==(const PlaybackSpeedChanged &, const PlaybackSpeedChanged &) -> bool = default;
};
struct FpsChanged {
    double fps = 60.0;
    friend auto operator==(const FpsChanged &, const FpsChanged &) -> bool = default;
};
struct TotalFramesChanged {
    int totalFrames = 0;
    friend auto operator==(const TotalFramesChanged &, const TotalFramesChanged &) -> bool = default;
};
/// 再生クロックの周期通知。elapsed は現在の再生区間の開始からの経過時間。
struct PlaybackTicked {
    std::chrono::nanoseconds elapsed{0};
    friend auto operator==(const PlaybackTicked &, const PlaybackTicked &) -> bool = default;
};

using Action = std::variant<PlayRequested, PauseRequested, PlayToggleTapped, SeekRequested, ScrubBegan, ScrubMoved, ScrubEnded, PlaybackSpeedChanged, FpsChanged, TotalFramesChanged, PlaybackTicked>;

} // namespace zexium::Features::Transport
