#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <zexium/features/system_settings/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::SystemSettings {

static_assert(Tca::Reducer<Feature>);

namespace {

using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingValue;
using Effect = Tca::Effect<Action>;

[[nodiscard]] auto isSpace(char character) -> bool { return std::string_view{" \t\r\n\v\f"}.contains(character); }

[[nodiscard]] auto trimmed(std::string_view text) -> std::string_view {
    while (!text.empty() && isSpace(text.front()))
        text.remove_prefix(1);
    while (!text.empty() && isSpace(text.back()))
        text.remove_suffix(1);
    return text;
}

/// 改行（LF、CRLF）で区切り、各行を trim して空行を除く。
[[nodiscard]] auto parsePaths(std::string_view text) -> SettingArray {
    SettingArray paths;
    while (!text.empty()) {
        const auto lineEnd = text.find('\n');
        const std::string_view line = trimmed(text.substr(0, lineEnd));
        if (!line.empty())
            paths.emplace_back(std::string{line});
        text = lineEnd == std::string_view::npos ? std::string_view{} : text.substr(lineEnd + 1);
    }
    return paths;
}

void setShortcut(SettingObject &draft, std::string actionId, std::string accelerator) {
    const SettingValue *current = Clients::find(draft, "shortcuts");
    const auto *currentObject = current == nullptr ? nullptr : current->get<SettingObject>();
    SettingObject shortcuts = currentObject == nullptr ? SettingObject{} : *currentObject;
    Clients::set(shortcuts, std::move(actionId), SettingValue{std::move(accelerator)});
    Clients::set(draft, "shortcuts", SettingValue{std::move(shortcuts)});
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &) const noexcept -> Effect {
    std::visit(Tca::Overloaded{
                   [&state](DraftValueChanged changed) { Clients::set(state.draft, std::move(changed.key), std::move(changed.value)); },
                   [&state](ShortcutChanged changed) { setShortcut(state.draft, std::move(changed.actionId), std::move(changed.accelerator)); },
                   [&state](const PluginPathsEdited &edited) { Clients::set(state.draft, "pluginPaths" + edited.format, SettingValue{parsePaths(edited.text)}); },
                   [](const ReloadTapped &) {},
                   [](const ApplyTapped &) {},
                   [](const OkTapped &) {},
                   [](const CloseTapped &) {},
               },
               std::move(action));
    return Effect::none();
}

} // namespace zexium::Features::SystemSettings
