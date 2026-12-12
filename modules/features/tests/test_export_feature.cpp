#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <doctest/doctest.h>
#include <expected>
#include <zexium/features/export_video/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::ExportVideo;
using Clients::ExportError;
using Clients::ExportProgress;
using Clients::ExportRequest;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

/// progress を順に通知し、error があれば失敗、無ければ成功で戻る EncoderClient。
[[nodiscard]] auto encoder(std::vector<ExportProgress> progress, std::optional<ExportError> error) -> Clients::EncoderClient {
    auto client = Clients::EncoderClient::testValue();
    client.run = [progress = std::move(progress), error = std::move(error)](const ExportRequest &, const Clients::EncoderClient::Progress &onProgress, const Clients::EncoderClient::Cancelled &) -> std::expected<void, ExportError> {
        for (const auto &step : progress)
            onProgress(step);
        if (error)
            return std::unexpected{*error};
        return {};
    };
    return client;
}

[[nodiscard]] auto dependencies(Clients::EncoderClient client) -> Tca::Dependencies { return Tca::Dependencies{}.with(std::move(client)); }

} // namespace

TEST_CASE("export reports progress and succeeds") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(encoder({{1, 2}, {2, 2}}, std::nullopt)), scheduler, failures.handler()};
        store.send(Action{ExportTapped{ExportRequest{}}}, [](State &expected) { expected.isExporting = true; });
        store.receive(Action{ProgressReported{{1, 2}}}, [](State &expected) {
            expected.doneFrames = 1;
            expected.totalFrames = 2;
        });
        store.receive(Action{ProgressReported{{2, 2}}}, [](State &expected) { expected.doneFrames = 2; });
        store.receive(Action{ExportSucceeded{}}, [](State &expected) {
            expected.isExporting = false;
            expected.outcome = Outcome{.kind = Outcome::Kind::succeeded, .failure = std::nullopt, .detail = {}};
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("an encoder failure becomes a failed outcome with its kind") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        const ExportError error{ExportError::Kind::encoderInitFailed, "no encoder"};
        Harness store{State{}, Feature{}, dependencies(encoder({}, error)), scheduler, failures.handler()};
        store.send(Action{ExportTapped{ExportRequest{}}}, [](State &expected) { expected.isExporting = true; });
        store.receive(Action{ExportFailed{error}}, [](State &expected) {
            expected.isExporting = false;
            expected.outcome = Outcome{.kind = Outcome::Kind::failed, .failure = ExportError::Kind::encoderInitFailed, .detail = "no encoder"};
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("a client-reported cancellation becomes a cancelled outcome") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        const ExportError error{ExportError::Kind::cancelled, {}};
        Harness store{State{}, Feature{}, dependencies(encoder({}, error)), scheduler, failures.handler()};
        store.send(Action{ExportTapped{ExportRequest{}}}, [](State &expected) { expected.isExporting = true; });
        store.receive(Action{ExportFailed{error}}, [](State &expected) {
            expected.isExporting = false;
            expected.outcome = Outcome{.kind = Outcome::Kind::cancelled, .failure = std::nullopt, .detail = {}};
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("exportTapped while exporting is ignored") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.isExporting = true}, Feature{}, dependencies(Clients::EncoderClient::testValue()), scheduler, failures.handler()};
        store.send(Action{ExportTapped{ExportRequest{}}});
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("cancelTapped finishes immediately and drops late results") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{.isExporting = true, .doneFrames = 3, .totalFrames = 9}, Feature{}, dependencies(Clients::EncoderClient::testValue()), scheduler, failures.handler()};
        store.send(Action{CancelTapped{}}, [](State &expected) {
            expected.isExporting = false;
            expected.outcome = Outcome{.kind = Outcome::Kind::cancelled, .failure = std::nullopt, .detail = {}};
        });
        store.send(Action{CancelTapped{}});
        store.send(Action{ProgressReported{{4, 9}}});
    }
    CHECK(failures.messages.empty());
}
