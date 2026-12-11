#pragma once
#include <functional>
#include <memory>
#include <utility>
#include <zexium/tca/runner_core.hpp>

namespace zexium::Tca::detail {

/// RunnerCore の所有者。破棄時に close() する。メインスレッド専用。コピー・ムーブ不可。
template <ActionLike A> class EffectRunner {
  public:
    EffectRunner(Executor executor, std::function<void(A)> deliver) : m_core(std::make_shared<RunnerCore<A>>(std::move(executor), std::move(deliver))) {}
    ~EffectRunner() { m_core->close(); }
    EffectRunner(const EffectRunner &) = delete;
    auto operator=(const EffectRunner &) -> EffectRunner & = delete;
    EffectRunner(EffectRunner &&) = delete;
    auto operator=(EffectRunner &&) -> EffectRunner & = delete;

    void start(Effect<A> effect) { m_core->start(std::move(effect), {}); }
    [[nodiscard]] auto inFlight() const noexcept -> std::size_t { return m_core->inFlight(); }

  private:
    std::shared_ptr<RunnerCore<A>> m_core;
};

} // namespace zexium::Tca::detail
