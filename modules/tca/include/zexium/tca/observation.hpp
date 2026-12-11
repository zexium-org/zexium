#pragma once
#include <functional>
#include <memory>
#include <type_traits>
#include <utility>
#include <vector>

namespace zexium::Tca {

/// 購読の RAII ハンドル。破棄または reset() で解除する。ムーブのみ。メインスレッド専用。
class Subscription {
  public:
    Subscription() noexcept = default;
    explicit Subscription(std::function<void()> cancel) : m_guard(std::make_unique<Guard>(std::move(cancel))) {}
    void reset() noexcept { m_guard.reset(); }

  private:
    struct Guard {
        explicit Guard(std::function<void()> cancel) : m_cancel(std::move(cancel)) {}
        ~Guard() {
            if (m_cancel)
                m_cancel();
        }
        Guard(const Guard &) = delete;
        auto operator=(const Guard &) -> Guard & = delete;
        Guard(Guard &&) = delete;
        auto operator=(Guard &&) -> Guard & = delete;
        std::function<void()> m_cancel;
    };
    std::unique_ptr<Guard> m_guard;
};

namespace detail {

template <class S> struct Observer {
    bool active = true;
    std::function<void(const S &)> notify;
};

/// 購読者の一覧。解除済み購読者は通知中でも呼ばれない。
template <class S> struct ObserverList {
    std::vector<std::shared_ptr<Observer<S>>> items;

    /// 返す Subscription は一覧を weak_ptr で参照する。一覧の破棄後に解除しても安全。
    [[nodiscard]] static auto subscribe(const std::shared_ptr<ObserverList> &list, std::function<void(const S &)> notify) -> Subscription {
        auto observer = std::make_shared<Observer<S>>();
        observer->notify = std::move(notify);
        list->items.push_back(observer);
        return Subscription{[registry = std::weak_ptr<ObserverList>{list}, observer] {
            observer->active = false;
            if (const auto alive = registry.lock())
                std::erase(alive->items, observer);
        }};
    }

    void notifyAll(const S &state) const {
        if (items.empty())
            return;
        const auto snapshot = items;
        for (const auto &observer : snapshot)
            if (observer->active)
                observer->notify(state);
    }
};

/// projector の結果が equal で変化したときだけ handler を呼ぶ通知関数を作る。初期値は initial から取る。
template <class S, class P, class H, class E> [[nodiscard]] auto gate(const S &initial, P projector, H handler, E equal) -> std::function<void(const S &)> {
    using Projected = std::remove_cvref_t<std::invoke_result_t<const P &, const S &>>;
    Projected last = projector(initial);
    return [projector = std::move(projector), handler = std::move(handler), equal = std::move(equal), last = std::move(last)](const S &state) mutable {
        Projected current = projector(state);
        if (equal(current, last))
            return;
        last = std::move(current);
        handler(std::as_const(last));
    };
}

} // namespace detail
} // namespace zexium::Tca
