#pragma once
#include <functional>

namespace zexium::Clients {

namespace detail {

/// 未実装 Client の呼び出しは、テストの依存指定漏れ。名前を stderr へ出力して異常終了する。
[[noreturn]] void reportUnimplemented(const char *name) noexcept;

template <class F> struct UnimplementedOf;

template <class R, class... Args> struct UnimplementedOf<std::function<R(Args...)>> {
    /// 寿命の証明: name は呼び出し側の文字列リテラル（静的記憶域期間）を指す。クロージャより長く生存する。
    [[nodiscard]] static auto make(const char *name) -> std::function<R(Args...)> {
        return [name](Args...) -> R { reportUnimplemented(name); };
    }
};

} // namespace detail

/// 呼び出し時に異常終了する std::function F（Client のテスト既定値）。F は std::function の特殊化。
template <class F> [[nodiscard]] auto unimplemented(const char *name) -> F { return detail::UnimplementedOf<F>::make(name); }

} // namespace zexium::Clients
