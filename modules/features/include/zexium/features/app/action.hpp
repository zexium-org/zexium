#pragma once
#include <variant>
#include <zexium/features/about/action.hpp>
#include <zexium/features/export_video/action.hpp>
#include <zexium/features/media/action.hpp>
#include <zexium/features/mods/action.hpp>
#include <zexium/features/packages/action.hpp>
#include <zexium/features/settings/action.hpp>
#include <zexium/features/system_settings/action.hpp>
#include <zexium/features/transport/action.hpp>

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

/// 子 Action（Settings、About、SystemSettings、Transport、ExportVideo、Media、Packages、Mods）は選択肢としてそのまま含む。
using Action = std::variant<AppStarted, AboutMenuTapped, SystemSettingsMenuTapped, DestinationDismissed, Settings::Action, About::Action, SystemSettings::Action, Transport::Action, ExportVideo::Action, Media::Action, Packages::Action, Mods::Action>;

} // namespace zexium::Features::App
