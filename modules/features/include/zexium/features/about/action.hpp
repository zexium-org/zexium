#pragma once
#include <variant>

namespace zexium::Features::About {

/// 閉じる操作。親（App）が処理する。
struct CloseTapped {
    friend auto operator==(const CloseTapped &, const CloseTapped &) -> bool = default;
};

using Action = std::variant<CloseTapped>;

} // namespace zexium::Features::About
