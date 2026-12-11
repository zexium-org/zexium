#pragma once
#include <concepts>
#include <functional>
#include <memory>
#include <type_traits>
#include <utility>
#include <zexium/tca/concepts.hpp>

namespace zexium::Tca {

/// Effect から Action を投入するハンドル。任意のスレッドから呼べる。取り消し済みの投入は捨てる。
template <ActionLike A> class Send {
  public:
    Send(std::function<void(A)> post, std::function<bool()> cancelled) : m_channel(std::make_shared<Channel>(Channel{std::move(post), std::move(cancelled)})) {}

    void operator()(A action) const {
        if (!cancelled())
            m_channel->post(std::move(action));
    }

    [[nodiscard]] auto cancelled() const -> bool { return m_channel->cancelled(); }

    /// f: Source -> A を前置した Send<Source>。子 Action を親 Action へ写す際に使う。
    template <ActionLike Source, class F>
        requires std::copy_constructible<F> && std::invocable<const F &, Source> && std::convertible_to<std::invoke_result_t<const F &, Source>, A>
    [[nodiscard]] auto contramap(F f) const -> Send<Source> {
        return Send<Source>{[self = *this, f = std::move(f)](Source source) { self(A(f(std::move(source)))); }, [self = *this] { return self.cancelled(); }};
    }

  private:
    struct Channel {
        std::function<void(A)> post;
        std::function<bool()> cancelled;
    };
    std::shared_ptr<const Channel> m_channel;
};

} // namespace zexium::Tca
