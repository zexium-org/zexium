#pragma once
#include <functional>
#include <utility>
#include <zexium/tca/action_path.hpp>
#include <zexium/tca/observation.hpp>

namespace zexium::Tca {

/// 親 Store の部分状態への射影。メインスレッド専用。
/// Binding は親 Store を参照するため、ScopedStore は親 Store より長く生存してはならない（合成ルートが保証する）。
template <StateLike S, ActionLike A> class ScopedStore {
  public:
    struct Binding {
        std::function<const S &()> read;
        std::function<void(A)> send;
        std::function<Subscription(std::function<void(const S &)>)> subscribe;
    };

    explicit ScopedStore(Binding binding) : m_binding(std::move(binding)) {}

    [[nodiscard]] auto state() const -> const S & { return m_binding.read(); }
    void send(A action) const { m_binding.send(std::move(action)); }

    /// projector の結果が equal で変化したときだけ handler を呼ぶ。登録時点の値を基準とし、初回呼び出しはしない。
    template <class P, class H, class E = std::equal_to<>>
        requires std::invocable<const P &, const S &>
    [[nodiscard]] auto observe(P projector, H handler, E equal = {}) const -> Subscription {
        return m_binding.subscribe(detail::gate<S>(state(), std::move(projector), std::move(handler), std::move(equal)));
    }

    /// 子 State への射影。Child は A（variant）の選択肢にちょうど 1 つ含まれる。
    template <ActionLike Child, StateLike ChildState> [[nodiscard]] auto scope(ChildState S::*member) const -> ScopedStore<ChildState, Child> {
        return ScopedStore<ChildState, Child>{typename ScopedStore<ChildState, Child>::Binding{
            .read = [parent = m_binding, member]() -> const ChildState & { return parent.read().*member; },
            .send = [parent = m_binding](Child action) { parent.send(EmbedAction<A, Child>{}(std::move(action))); },
            .subscribe = [parent = m_binding, member](std::function<void(const ChildState &)> notify) { return parent.subscribe([notify = std::move(notify), member](const S &state) { notify(state.*member); }); }}};
    }

  private:
    Binding m_binding;
};

} // namespace zexium::Tca
