#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <chrono>
#include <doctest/doctest.h>
#include <vector>
#include <zexium/clients/playback_clock.hpp>
#include <zexium/features/transport/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::Transport;
using namespace std::chrono_literals;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

/// run() が elapsed の列を順に通知して戻る PlaybackClock。
[[nodiscard]] auto clockTicking(std::vector<std::chrono::nanoseconds> ticks) -> Clients::PlaybackClock {
    auto clock = Clients::PlaybackClock::testValue();
    clock.run = [ticks = std::move(ticks)](Clients::PlaybackClock::Duration, const Clients::PlaybackClock::Cancelled &, const Clients::PlaybackClock::Tick &onTick) {
        for (const auto elapsed : ticks)
            onTick(elapsed);
    };
    return clock;
}

[[nodiscard]] auto dependencies(std::vector<std::chrono::nanoseconds> ticks) -> Tca::Dependencies { return Tca::Dependencies{}.with(clockTicking(std::move(ticks))); }

} // namespace

TEST_CASE("play starts the clock and ticks advance the frame from the start frame") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.currentFrame = 10}, Feature{}, dependencies({500ms}), scheduler, failures.handler()};
        store.send(Action{PlayRequested{}}, [](State &expected) {
            expected.isPlaying = true;
            expected.playStartFrame = 10;
        });
        store.receive(Action{PlaybackTicked{500ms}}, [](State &expected) { expected.currentFrame = 40; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("playback speed scales the frame advance") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.playbackSpeed = 2.0}, Feature{}, dependencies({500ms}), scheduler, failures.handler()};
        store.send(Action{PlayRequested{}}, [](State &expected) { expected.isPlaying = true; });
        store.receive(Action{PlaybackTicked{500ms}}, [](State &expected) { expected.currentFrame = 60; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("play while playing and pause while paused do nothing") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{PauseRequested{}});
        store.send(Action{PlayRequested{}}, [](State &expected) { expected.isPlaying = true; });
        store.send(Action{PlayRequested{}});
        store.send(Action{PauseRequested{}}, [](State &expected) { expected.isPlaying = false; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("toggle switches between playing and paused") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{PlayToggleTapped{}}, [](State &expected) { expected.isPlaying = true; });
        store.send(Action{PlayToggleTapped{}}, [](State &expected) { expected.isPlaying = false; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("seek while paused only moves the frame") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{SeekRequested{120}}, [](State &expected) { expected.currentFrame = 120; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("seek while playing rebases the clock to the new frame") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.isPlaying = true}, Feature{}, dependencies({500ms}), scheduler, failures.handler()};
        store.send(Action{SeekRequested{100}}, [](State &expected) {
            expected.currentFrame = 100;
            expected.playStartFrame = 100;
        });
        store.receive(Action{PlaybackTicked{500ms}}, [](State &expected) { expected.currentFrame = 130; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("scrub pauses playback, deduplicates positions and resumes at the end") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.isPlaying = true}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{ScrubBegan{}}, [](State &expected) {
            expected.resumeAfterScrub = true;
            expected.isPlaying = false;
        });
        store.send(Action{ScrubMoved{50}}, [](State &expected) {
            expected.lastScrubFrame = 50;
            expected.currentFrame = 50;
        });
        store.send(Action{ScrubMoved{50}});
        store.send(Action{ScrubEnded{}}, [](State &expected) {
            expected.lastScrubFrame = -1;
            expected.resumeAfterScrub = false;
            expected.isPlaying = true;
            expected.playStartFrame = 50;
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("scrub from a paused state stays paused") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{ScrubBegan{}});
        store.send(Action{ScrubEnded{}});
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("speed and fps changes below the epsilon are ignored; larger ones rebase while playing") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.currentFrame = 7, .isPlaying = true}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{PlaybackSpeedChanged{1.0001}});
        store.send(Action{PlaybackSpeedChanged{0.5}}, [](State &expected) {
            expected.playbackSpeed = 0.5;
            expected.playStartFrame = 7;
        });
        store.send(Action{FpsChanged{60.0001}});
        store.send(Action{FpsChanged{30.0}}, [](State &expected) { expected.fps = 30.0; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("ticks are ignored while paused or when fps is not positive") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{PlaybackTicked{1s}});
        store.send(Action{TotalFramesChanged{900}}, [](State &expected) { expected.totalFrames = 900; });
    }
    {
        Harness store{State{.isPlaying = true, .fps = 0.0}, Feature{}, dependencies({}), scheduler, failures.handler()};
        store.send(Action{PlaybackTicked{1s}});
    }
    CHECK(failures.messages.empty());
}
