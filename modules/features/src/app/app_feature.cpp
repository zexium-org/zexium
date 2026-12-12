#include <algorithm>
#include <string>
#include <utility>
#include <variant>
#include <vector>
#include <zexium/clients/setting_value.hpp>
#include <zexium/core/version.hpp>
#include <zexium/features/about/feature.hpp>
#include <zexium/features/app/feature.hpp>
#include <zexium/features/app/package_repositories.hpp>
#include <zexium/features/export_video/feature.hpp>
#include <zexium/features/media/feature.hpp>
#include <zexium/features/mods/feature.hpp>
#include <zexium/features/packages/feature.hpp>
#include <zexium/features/settings/feature.hpp>
#include <zexium/features/system_settings/feature.hpp>
#include <zexium/features/transport/feature.hpp>
#include <zexium/tca/action_path.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>
#include <zexium/tca/reducers.hpp>

namespace zexium::Features::App {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;

/// 環境設定画面が提示中ならその状態（変更可）、それ以外は nullptr。
[[nodiscard]] auto editorOf(State &state) -> SystemSettings::State * { return state.destination.has_value() ? std::get_if<SystemSettings::State>(&*state.destination) : nullptr; }

/// 編集中の設定を Settings へ確定する。Settings の Effect（保存）を親 Action へ持ち上げて返す。
[[nodiscard]] auto applyDraft(State &state, const Tca::Dependencies &dependencies) -> Effect {
    const SystemSettings::State *editor = editorOf(state);
    if (editor == nullptr)
        return Effect::none();
    auto applied = Settings::Action{Settings::DraftApplied{editor->draft}};
    return Settings::Feature{}.reduce(state.settings, std::move(applied), dependencies).map<Action>(Tca::EmbedAction<Action, Settings::Action>{});
}

/// 環境設定画面の確定、再読込、閉じる操作。編集操作は子 Reducer が処理済み。
[[nodiscard]] auto coordinateSystemSettings(State &state, const SystemSettings::Action &action, const Tca::Dependencies &dependencies) -> Effect {
    return std::visit(Tca::Overloaded{
                          [&state](const SystemSettings::ReloadTapped &) -> Effect {
                              if (SystemSettings::State *editor = editorOf(state))
                                  editor->draft = state.settings.values;
                              return Effect::none();
                          },
                          [&](const SystemSettings::ApplyTapped &) -> Effect { return applyDraft(state, dependencies); },
                          [&](const SystemSettings::OkTapped &) -> Effect {
                              Effect saved = applyDraft(state, dependencies);
                              if (editorOf(state) != nullptr)
                                  state.destination.reset();
                              return saved;
                          },
                          [&state](const SystemSettings::CloseTapped &) -> Effect {
                              if (editorOf(state) != nullptr)
                                  state.destination.reset();
                              return Effect::none();
                          },
                          [](const auto &) -> Effect { return Effect::none(); },
                      },
                      action);
}

/// 設定 packageRepositoryUrls を urls へ置換する。Settings の Effect（保存）を親 Action へ持ち上げて返す。
[[nodiscard]] auto storeRepositoryUrls(State &state, const std::vector<std::string> &urls, const Tca::Dependencies &dependencies) -> Effect {
    Clients::SettingArray array;
    for (const std::string &url : urls)
        array.emplace_back(url);
    auto changed = Settings::Action{Settings::ValueChanged{"packageRepositoryUrls", Clients::SettingValue{std::move(array)}}};
    return Settings::Feature{}.reduce(state.settings, std::move(changed), dependencies).map<Action>(Tca::EmbedAction<Action, Settings::Action>{});
}

/// リポジトリ一覧は設定が所有する。パッケージ機能が要求する同期、追加、削除をここで設定と結び付ける。
[[nodiscard]] auto coordinatePackages(State &state, const Packages::Action &action, const Tca::Dependencies &dependencies) -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](const Packages::RefreshTapped &) -> Effect {
                              auto requested = Packages::Action{Packages::RefreshRequested{packageRepositoryUrls(state.settings)}};
                              return Packages::Feature{}.reduce(state.packages, std::move(requested), dependencies).map<Action>(Tca::EmbedAction<Action, Packages::Action>{});
                          },
                          [&](const Packages::AddRepositoryTapped &added) -> Effect {
                              std::vector<std::string> urls = packageRepositoryUrls(state.settings);
                              if (added.url.empty() || std::ranges::contains(urls, added.url))
                                  return Effect::none();
                              urls.push_back(added.url);
                              return storeRepositoryUrls(state, urls, dependencies);
                          },
                          [&](const Packages::RemoveRepositoryTapped &removed) -> Effect {
                              std::vector<std::string> urls = packageRepositoryUrls(state.settings);
                              if (std::erase(urls, removed.url) == 0)
                                  return Effect::none();
                              return storeRepositoryUrls(state, urls, dependencies);
                          },
                          [](const auto &) -> Effect { return Effect::none(); },
                      },
                      action);
}

/// 子 Reducer では完結しない遷移と、子 Action に対する親の処理。
[[nodiscard]] auto coordinate(State &state, Action action, const Tca::Dependencies &dependencies) -> Effect {
    return std::visit(Tca::Overloaded{
                          [&state](const AppStarted &) -> Effect {
                              state.started = true;
                              return Effect::none();
                          },
                          [&state](const AboutMenuTapped &) -> Effect {
                              state.destination = About::State{.version = zexium::VERSION_STRING, .codename = zexium::VERSION_CODENAME};
                              return Effect::none();
                          },
                          [&state](const SystemSettingsMenuTapped &) -> Effect {
                              state.destination = SystemSettings::State{.draft = state.settings.values};
                              return Effect::none();
                          },
                          [&state](const DestinationDismissed &) -> Effect {
                              state.destination.reset();
                              return Effect::none();
                          },
                          [&state](const About::Action &) -> Effect {
                              if (aboutOf(state) != nullptr)
                                  state.destination.reset();
                              return Effect::none();
                          },
                          [&](const SystemSettings::Action &child) -> Effect { return coordinateSystemSettings(state, child, dependencies); },
                          [&](const Packages::Action &child) -> Effect { return coordinatePackages(state, child, dependencies); },
                          [](const Settings::Action &) -> Effect { return Effect::none(); },
                          [](const Transport::Action &) -> Effect { return Effect::none(); },
                          [](const ExportVideo::Action &) -> Effect { return Effect::none(); },
                          [](const Media::Action &) -> Effect { return Effect::none(); },
                          [](const Mods::Action &) -> Effect { return Effect::none(); },
                      },
                      std::move(action));
}

[[nodiscard]] auto makeReducer() {
    return Tca::combine(Tca::scope<Action>(&State::settings, Settings::Feature{}), Tca::scope<Action>(&State::transport, Transport::Feature{}), Tca::scope<Action>(&State::exportVideo, ExportVideo::Feature{}),
                        Tca::scope<Action>(&State::media, Media::Feature{}), Tca::scope<Action>(&State::packages, Packages::Feature{}), Tca::scope<Action>(&State::mods, Mods::Feature{}),
                        Tca::presents<Action>(&State::destination, SystemSettings::Feature{}), Tca::presents<Action>(&State::destination, About::Feature{}), Tca::reduce<State, Action>(&coordinate));
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action> {
    static const auto reducer = makeReducer();
    return reducer.reduce(state, std::move(action), dependencies);
}

} // namespace zexium::Features::App
