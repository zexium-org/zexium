#pragma once
#include <concepts>
#include <variant>

namespace zexium::Tca {

namespace detail {
template <class T> inline constexpr bool IsVariant = false;
template <class... Ts> inline constexpr bool IsVariant<std::variant<Ts...>> = true;
} // namespace detail

/// State: 値型。コピー可能かつ等価比較可能。ポインタ・ハンドルの禁止は規約（PLAN T1）。
template <class S>
concept StateLike = std::copyable<S> && std::equality_comparable<S>;

/// Action: 閉じた直和型。std::variant の特殊化かつコピー可能（PLAN T2）。
template <class A>
concept ActionLike = detail::IsVariant<A> && std::copyable<A>;

} // namespace zexium::Tca
