#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <doctest/doctest.h>
#include <expected>
#include <map>
#include <zexium/features/media/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::Media;
using Clients::MediaError;
using Clients::MediaInfo;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

[[nodiscard]] auto info() -> MediaInfo { return MediaInfo{.hasVideo = true, .width = 1920, .height = 1080, .framesPerSecond = 30.0, .durationSeconds = 2.0}; }

/// "ok.mp4" だけ成功する MediaClient。
[[nodiscard]] auto dependencies() -> Tca::Dependencies {
    auto client = Clients::MediaClient::testValue();
    client.probe = [](std::string_view path) -> std::expected<MediaInfo, MediaError> {
        if (path == "ok.mp4")
            return info();
        return std::unexpected{MediaError{MediaError::Kind::notFound, std::string{path}}};
    };
    return Tca::Dependencies{}.with(std::move(client));
}

} // namespace

TEST_CASE("import probes the file and stores its info") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(), scheduler, failures.handler()};
        store.send(Action{ImportRequested{"ok.mp4"}}, [](State &expected) { expected.assets.push_back(Asset{.path = "ok.mp4", .info = std::nullopt, .error = std::nullopt}); });
        store.receive(Action{ProbeFinished{"ok.mp4", info()}}, [](State &expected) { expected.assets.front().info = info(); });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("a failed probe is recorded and a repeated import retries it") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(), scheduler, failures.handler()};
        const MediaError error{MediaError::Kind::notFound, "bad.mp4"};
        store.send(Action{ImportRequested{"bad.mp4"}}, [](State &expected) { expected.assets.push_back(Asset{.path = "bad.mp4", .info = std::nullopt, .error = std::nullopt}); });
        store.receive(Action{ProbeFailed{"bad.mp4", error}}, [&](State &expected) { expected.assets.front().error = error; });
        store.send(Action{ImportRequested{"bad.mp4"}}, [](State &expected) { expected.assets.front().error.reset(); });
        store.receive(Action{ProbeFailed{"bad.mp4", error}}, [&](State &expected) { expected.assets.front().error = error; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("importing a known path does nothing") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        State initial;
        initial.assets.push_back(Asset{.path = "ok.mp4", .info = info(), .error = std::nullopt});
        initial.assets.push_back(Asset{.path = "busy.mp4", .info = std::nullopt, .error = std::nullopt});
        Harness store{initial, Feature{}, dependencies(), scheduler, failures.handler()};
        store.send(Action{ImportRequested{"ok.mp4"}});
        store.send(Action{ImportRequested{"busy.mp4"}});
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("a probe result for a removed asset is dropped") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(), scheduler, failures.handler()};
        store.send(Action{ImportRequested{"ok.mp4"}}, [](State &expected) { expected.assets.push_back(Asset{.path = "ok.mp4", .info = std::nullopt, .error = std::nullopt}); });
        store.send(Action{AssetRemoved{"ok.mp4"}}, [](State &expected) { expected.assets.clear(); });
        store.receive(Action{ProbeFinished{"ok.mp4", info()}});
    }
    CHECK(failures.messages.empty());
}
