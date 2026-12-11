#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <string>
#include <vector>
#include <zexium/features/app/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using Features::App::Action;
using Features::App::AppStarted;
using Features::App::Feature;
using Features::App::State;

TEST_CASE("appStarted marks the app as started") {
    std::vector<std::string> failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Tca::Testing::TestStore<Feature> store{State{}, Feature{}, Tca::Dependencies{}, scheduler, [&failures](const std::string &message) { failures.push_back(message); }};
        store.send(Action{AppStarted{}}, [](State &expected) { expected.started = true; });
    }
    CHECK(failures.empty());
}

TEST_CASE("appStarted is idempotent") {
    std::vector<std::string> failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Tca::Testing::TestStore<Feature> store{State{.started = true}, Feature{}, Tca::Dependencies{}, scheduler, [&failures](const std::string &message) { failures.push_back(message); }};
        store.send(Action{AppStarted{}});
    }
    CHECK(failures.empty());
}
