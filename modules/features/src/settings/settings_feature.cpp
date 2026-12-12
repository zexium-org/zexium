#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <zexium/clients/settings_storage_client.hpp>
#include <zexium/features/settings/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::Settings {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;
using Clients::SettingObject;
using Clients::SettingValue;

/// キーが "_" で始まる値は実行時専用（例: _runtime_projectSampleRate）。保存しない。
[[nodiscard]] auto isPersistent(std::string_view key) -> bool { return !key.starts_with('_'); }

/// key を value へ設定する。値が変わったときだけ true。
[[nodiscard]] auto assign(State &state, std::string key, SettingValue value) -> bool {
    if (const SettingValue *current = Clients::find(state.values, key); current != nullptr && *current == value)
        return false;
    Clients::set(state.values, std::move(key), std::move(value));
    return true;
}

/// values の保存を補助スレッドで行う。Client は値でコピーする（Dependencies の参照は非同期処理へ渡さない）。
[[nodiscard]] auto saveEffect(const SettingObject &values, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([storage = dependencies.get<Clients::SettingsStorageClient>(), values](Tca::Send<Action> send) {
        auto result = storage.save(values);
        if (result)
            send(Action{SaveFinished{}});
        else
            send(Action{SaveFailed{std::move(result).error()}});
    });
}

/// 保存を要求する。実行中なら 1 件に畳み、完了時に最新の values で再実行する。
[[nodiscard]] auto requestSave(State &state, const Tca::Dependencies &dependencies) -> Effect {
    if (state.savePhase != SavePhase::idle) {
        state.savePhase = SavePhase::inFlightWithPending;
        return Effect::none();
    }
    state.savePhase = SavePhase::inFlight;
    return saveEffect(state.values, dependencies);
}

/// 保存の完了（成否を問わない）。畳まれた要求があれば最新の values で保存を続ける。
[[nodiscard]] auto settleSave(State &state, const Tca::Dependencies &dependencies) -> Effect {
    if (state.savePhase != SavePhase::inFlightWithPending) {
        state.savePhase = SavePhase::idle;
        return Effect::none();
    }
    state.savePhase = SavePhase::inFlight;
    return saveEffect(state.values, dependencies);
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](ValueChanged changed) -> Effect {
                              const bool persistent = isPersistent(changed.key);
                              const bool modified = assign(state, std::move(changed.key), std::move(changed.value));
                              return modified && persistent ? requestSave(state, dependencies) : Effect::none();
                          },
                          [&](DraftApplied applied) -> Effect {
                              bool modified = false;
                              for (auto &[key, value] : applied.draft)
                                  if (isPersistent(key))
                                      modified = assign(state, std::move(key), std::move(value)) || modified;
                              return modified ? requestSave(state, dependencies) : Effect::none();
                          },
                          [&](const WindowGeometryRecorded &recorded) -> Effect {
                              const bool modified = assign(state, windowGeometryKey(recorded.windowId), SettingValue{encodeWindowGeometry(recorded.geometry)});
                              return modified ? requestSave(state, dependencies) : Effect::none();
                          },
                          [&](const SaveFinished &) -> Effect {
                              state.failure.reset();
                              return settleSave(state, dependencies);
                          },
                          [&](SaveFailed failed) -> Effect {
                              state.failure = std::move(failed.error);
                              return settleSave(state, dependencies);
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::Settings
