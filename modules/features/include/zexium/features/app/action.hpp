#pragma once
#include <variant>

namespace zexium::Features::App {

/// 合成ルートが Store 生成直後に送る。アプリケーションの起動完了を表す事実。
struct AppStarted {
    friend auto operator==(const AppStarted &, const AppStarted &) -> bool = default;
};

using Action = std::variant<AppStarted>;

} // namespace zexium::Features::App
