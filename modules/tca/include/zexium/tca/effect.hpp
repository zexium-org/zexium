#pragma once
#include <algorithm>
#include <concepts>
#include <functional>
#include <iterator>
#include <memory>
#include <utility>
#include <variant>
#include <vector>
#include <zexium/tca/cancel_key.hpp>
#include <zexium/tca/concepts.hpp>
#include <zexium/tca/executor.hpp>
#include <zexium/tca/send.hpp>

namespace zexium::Tca::detail {
template <ActionLike A> class RunnerCore;
}

namespace zexium::Tca {

/// Reducer が返す副作用の記述。値として合成し、実行は Store が担う。move のみ。
template <ActionLike A> class Effect {
    struct Run {
        std::move_only_function<void(Send<A>)> work;
        std::vector<detail::CancelBinding> bindings;
    };
    struct Delay {
        std::chrono::nanoseconds duration;
        A action;
        std::vector<detail::CancelBinding> bindings;
    };
    struct Cancel {
        CancelKey key;
    };
    /// 各 step の全処理が完了してから次の step を開始する。
    struct Sequence {
        std::vector<std::shared_ptr<Effect>> steps;
        std::vector<detail::CancelBinding> bindings;
    };
    using Operation = std::variant<Run, Delay, Cancel, Sequence>;

  public:
    using Duration = Executor::Duration;
    /// 補助スレッドで実行する処理。Action の投入は Send 経由のみ。例外を投げてはならない。
    using Work = std::move_only_function<void(Send<A>)>;

    [[nodiscard]] static auto none() -> Effect { return {}; }
    [[nodiscard]] static auto run(Work work) -> Effect { return single(Run{std::move(work), {}}); }
    [[nodiscard]] static auto send(A action) -> Effect {
        return run([action = std::move(action)](Send<A> channel) { channel(action); });
    }
    [[nodiscard]] static auto after(Duration delay, A action) -> Effect { return single(Delay{delay, std::move(action), {}}); }
    [[nodiscard]] static auto cancel(CancelKey key) -> Effect { return single(Cancel{key}); }

    /// 並行実行。
    [[nodiscard]] static auto merge(std::vector<Effect> effects) -> Effect {
        Effect merged;
        for (auto &effect : effects)
            std::ranges::move(effect.m_operations, std::back_inserter(merged.m_operations));
        return merged;
    }
    template <std::same_as<Effect>... Es> [[nodiscard]] static auto merge(Es... effects) -> Effect { return merge(gather(std::move(effects)...)); }

    /// 逐次実行。前の Effect の全処理が完了してから次を開始する。
    [[nodiscard]] static auto concatenate(std::vector<Effect> effects) -> Effect {
        if (effects.size() < 2)
            return effects.empty() ? Effect{} : std::move(effects.front());
        Sequence sequence;
        for (auto &effect : effects)
            sequence.steps.push_back(std::make_shared<Effect>(std::move(effect)));
        return single(std::move(sequence));
    }
    template <std::same_as<Effect>... Es> [[nodiscard]] static auto concatenate(Es... effects) -> Effect { return concatenate(gather(std::move(effects)...)); }

    /// 配下の全処理へ取り消し ID を付与する。連結の内側も対象。cancel() で生成した処理は対象外。
    [[nodiscard]] auto cancellable(CancelKey key, bool cancelInFlight = false) && -> Effect {
        bind(detail::CancelBinding{key, cancelInFlight});
        return std::move(*this);
    }

    /// Action 型を f で写す。子 Reducer の Effect を親 Action へ持ち上げる際に使う。
    template <ActionLike B, class F>
        requires std::copy_constructible<F> && std::invocable<const F &, A> && std::convertible_to<std::invoke_result_t<const F &, A>, B>
    [[nodiscard]] auto map(F f) && -> Effect<B> {
        Effect<B> mapped;
        mapped.m_operations.reserve(m_operations.size());
        for (auto &operation : m_operations)
            mapped.m_operations.push_back(std::visit(
                [&]<class Op>(Op &op) -> typename Effect<B>::Operation {
                    if constexpr (std::same_as<Op, Run>) {
                        return typename Effect<B>::Run{typename Effect<B>::Work{[work = std::move(op.work), f](Send<B> parent) mutable { work(parent.template contramap<A>(f)); }}, std::move(op.bindings)};
                    } else if constexpr (std::same_as<Op, Delay>) {
                        return typename Effect<B>::Delay{op.duration, B(f(std::move(op.action))), std::move(op.bindings)};
                    } else if constexpr (std::same_as<Op, Cancel>) {
                        return typename Effect<B>::Cancel{op.key};
                    } else {
                        typename Effect<B>::Sequence sequence;
                        sequence.bindings = std::move(op.bindings);
                        for (auto &step : op.steps)
                            sequence.steps.push_back(std::make_shared<Effect<B>>(std::move(*step).template map<B>(f)));
                        return sequence;
                    }
                },
                operation));
        return mapped;
    }

    [[nodiscard]] auto empty() const noexcept -> bool { return m_operations.empty(); }

  private:
    template <ActionLike> friend class Effect;
    friend class detail::RunnerCore<A>;

    [[nodiscard]] static auto single(Operation operation) -> Effect {
        Effect effect;
        effect.m_operations.push_back(std::move(operation));
        return effect;
    }
    template <class... Es> [[nodiscard]] static auto gather(Es... effects) -> std::vector<Effect> {
        std::vector<Effect> list;
        list.reserve(sizeof...(Es));
        (list.push_back(std::move(effects)), ...);
        return list;
    }
    void bind(const detail::CancelBinding &binding) {
        for (auto &operation : m_operations)
            std::visit(
                [&]<class Op>(Op &op) {
                    if constexpr (!std::same_as<Op, Cancel>)
                        op.bindings.push_back(binding);
                    if constexpr (std::same_as<Op, Sequence>)
                        for (auto &step : op.steps)
                            step->bind(binding);
                },
                operation);
    }
    /// 実行系（RunnerCore）専用。所有権を移す。
    [[nodiscard]] auto release() && -> std::vector<Operation> { return std::move(m_operations); }

    std::vector<Operation> m_operations;
};

} // namespace zexium::Tca
