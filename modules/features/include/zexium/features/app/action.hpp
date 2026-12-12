#pragma once
#include <variant>
#include <zexium/features/about/action.hpp>
#include <zexium/features/settings/action.hpp>
#include <zexium/features/system_settings/action.hpp>

namespace zexium::Features::App {

/// 合成ルートが Store 生成直後に送る。アプリケーションの起動完了を表す事実。
struct AppStarted {
    friend auto operator==(const AppStarted &, const AppStarted &) -> bool = default;
};

/// メニューの「バージョン情報」が選ばれた。
struct AboutMenuTapped {
    friend auto operator==(const AboutMenuTapped &, const AboutMenuTapped &) -> bool = default;
};

/// メニューの「環境設定」が選ばれた。
struct SystemSettingsMenuTapped {
    friend auto operator==(const SystemSettingsMenuTapped &, const SystemSettingsMenuTapped &) -> bool = default;
};

/// 提示中の画面が OS 操作（ウィンドウの閉じるボタン等）で閉じられた。
struct DestinationDismissed {
    friend auto operator==(const DestinationDismissed &, const DestinationDismissed &) -> bool = default;
};

/// 子 Action（Settings、About、SystemSettings）は選択肢としてそのまま含む。
using Action = std::variant<AppStarted, AboutMenuTapped, SystemSettingsMenuTapped, DestinationDismissed, Settings::Action, About::Action, SystemSettings::Action>;

} // namespace zexium::Features::App
