#include <algorithm>
#include <chrono>
#include <utility>
#include <variant>
#include <zexium/clients/scheduler.hpp>
#include <zexium/clients/script_client.hpp>
#include <zexium/features/mods/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::Mods {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;

enum class CancelId { hook };

[[nodiscard]] auto clampInterval(int milliseconds) -> int { return std::max(milliseconds, 1); }

/// 寿命の証明: post へ渡す task は ScriptClient の複製と Send を値で保持する。Send は共有所有で、Store の破棄後は配送されない。
[[nodiscard]] auto startEffect(const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([scheduler = dependencies.get<Clients::Scheduler>(), script = dependencies.get<Clients::ScriptClient>()](Tca::Send<Action> send) {
        scheduler.post([script, send = std::move(send)]() mutable {
            script.start();
            send(Action{Started{}});
        });
    });
}

[[nodiscard]] auto updateEffect(const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([scheduler = dependencies.get<Clients::Scheduler>(), script = dependencies.get<Clients::ScriptClient>()](Tca::Send<Action>) { scheduler.post([script] { script.update(); }); });
}

[[nodiscard]] auto nextTick(const State &state) -> Effect { return Effect::after(std::chrono::milliseconds{state.hookIntervalMs}, Action{HookTicked{}}).cancellable(CancelId::hook, true); }

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](const StartRequested &requested) -> Effect {
                              if (state.phase != Phase::notStarted)
                                  return Effect::none();
                              state.phase = Phase::starting;
                              state.hookIntervalMs = clampInterval(requested.hookIntervalMs);
                              return startEffect(dependencies);
                          },
                          [&](const Started &) -> Effect {
                              if (state.phase != Phase::starting)
                                  return Effect::none();
                              state.phase = Phase::running;
                              return nextTick(state);
                          },
                          [&](const HookIntervalChanged &changed) -> Effect {
                              state.hookIntervalMs = clampInterval(changed.hookIntervalMs);
                              return Effect::none();
                          },
                          [&](const StopRequested &) -> Effect {
                              state.phase = Phase::notStarted;
                              return Effect::cancel(CancelId::hook);
                          },
                          [&](const HookTicked &) -> Effect {
                              if (state.phase != Phase::running)
                                  return Effect::none();
                              return Effect::merge(updateEffect(dependencies), nextTick(state));
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::Mods
