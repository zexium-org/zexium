#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <cstdint>
#include <doctest/doctest.h>
#include <zexium/features/system_settings/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::SystemSettings;
using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingValue;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

[[nodiscard]] auto text(const char *value) -> SettingValue { return SettingValue{std::string{value}}; }

} // namespace

TEST_CASE("draftValueChanged sets the key in the draft") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, Tca::Dependencies{}, scheduler, failures.handler()};
        store.send(Action{DraftValueChanged{"theme", text("Light")}}, [](State &expected) { Clients::set(expected.draft, "theme", text("Light")); });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("shortcutChanged updates one accelerator and keeps the others") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    SettingObject shortcuts;
    Clients::set(shortcuts, "project.new", text("Ctrl+N"));
    State initial;
    Clients::set(initial.draft, "shortcuts", SettingValue{shortcuts});
    {
        Harness store{initial, Feature{}, Tca::Dependencies{}, scheduler, failures.handler()};
        store.send(Action{ShortcutChanged{"project.save", "Ctrl+Alt+S"}}, [](State &expected) {
            SettingObject updated;
            Clients::set(updated, "project.new", text("Ctrl+N"));
            Clients::set(updated, "project.save", text("Ctrl+Alt+S"));
            Clients::set(expected.draft, "shortcuts", SettingValue{updated});
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("shortcutChanged creates the shortcuts object when the draft has none") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, Tca::Dependencies{}, scheduler, failures.handler()};
        store.send(Action{ShortcutChanged{"app.quit", "Ctrl+W"}}, [](State &expected) {
            SettingObject created;
            Clients::set(created, "app.quit", text("Ctrl+W"));
            Clients::set(expected.draft, "shortcuts", SettingValue{created});
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("pluginPathsEdited stores one trimmed path per non-empty line") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, Tca::Dependencies{}, scheduler, failures.handler()};
        store.send(Action{PluginPathsEdited{"LV2", "  /a/b \r\n\r\n/c\n   \n"}}, [](State &expected) { Clients::set(expected.draft, "pluginPathsLV2", SettingValue{SettingArray{text("/a/b"), text("/c")}}); });
        store.send(Action{PluginPathsEdited{"LV2", ""}}, [](State &expected) { Clients::set(expected.draft, "pluginPathsLV2", SettingValue{SettingArray{}}); });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("actions handled by the parent leave the draft unchanged") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, Tca::Dependencies{}, scheduler, failures.handler()};
        store.send(Action{ReloadTapped{}});
        store.send(Action{ApplyTapped{}});
        store.send(Action{OkTapped{}});
        store.send(Action{CloseTapped{}});
    }
    CHECK(failures.messages.empty());
}
