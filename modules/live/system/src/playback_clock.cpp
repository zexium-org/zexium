#include <algorithm>
#include <chrono>
#include <thread>
#include <zexium/live/system/playback_clock.hpp>

namespace zexium::LiveSystem {

namespace {

using Clients::PlaybackClock;
using Clock = std::chrono::steady_clock;

void run(PlaybackClock::Duration period, const PlaybackClock::Cancelled &cancelled, const PlaybackClock::Tick &onTick) {
    if (period <= PlaybackClock::Duration::zero())
        return;
    const auto start = Clock::now();
    PlaybackClock::Duration::rep nextPeriodIndex = 1;
    while (!cancelled()) {
        std::this_thread::sleep_until(start + period * nextPeriodIndex);
        if (cancelled())
            return;
        const auto elapsed = std::chrono::duration_cast<PlaybackClock::Duration>(Clock::now() - start);
        onTick(elapsed);
        nextPeriodIndex = std::max(nextPeriodIndex + 1, elapsed / period + 1);
    }
}

} // namespace

auto makePlaybackClock() -> Clients::PlaybackClock { return Clients::PlaybackClock{.run = run}; }

} // namespace zexium::LiveSystem
