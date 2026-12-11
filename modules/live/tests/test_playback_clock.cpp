#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <chrono>
#include <doctest/doctest.h>
#include <thread>
#include <zexium/live/system/playback_clock.hpp>

using namespace std::chrono_literals;
using zexium::Clients::PlaybackClock;

TEST_CASE("run emits ticks with monotonic elapsed time until cancelled") {
    const auto clock = zexium::LiveSystem::makePlaybackClock();
    int ticks = 0;
    bool monotonic = true;
    PlaybackClock::Duration last{};
    clock.run(
        1ms, [&ticks] { return ticks >= 5; },
        [&](PlaybackClock::Duration elapsed) {
            monotonic = monotonic && elapsed >= last;
            last = elapsed;
            ++ticks;
        });
    CHECK(ticks == 5);
    CHECK(monotonic);
    CHECK(last >= 5ms);
}

TEST_CASE("run returns without a tick when already cancelled") {
    const auto clock = zexium::LiveSystem::makePlaybackClock();
    int ticks = 0;
    clock.run(1ms, [] { return true; }, [&ticks](PlaybackClock::Duration) { ++ticks; });
    CHECK(ticks == 0);
}

TEST_CASE("run returns immediately for a non-positive period") {
    const auto clock = zexium::LiveSystem::makePlaybackClock();
    int ticks = 0;
    clock.run(0ms, [] { return false; }, [&ticks](PlaybackClock::Duration) { ++ticks; });
    clock.run(-1ms, [] { return false; }, [&ticks](PlaybackClock::Duration) { ++ticks; });
    CHECK(ticks == 0);
}

TEST_CASE("run skips periods missed by a slow tick handler") {
    const auto clock = zexium::LiveSystem::makePlaybackClock();
    int ticks = 0;
    clock.run(
        2ms, [&ticks] { return ticks >= 2; },
        [&ticks](PlaybackClock::Duration) {
            std::this_thread::sleep_for(20ms);
            ++ticks;
        });
    CHECK(ticks == 2);
}
