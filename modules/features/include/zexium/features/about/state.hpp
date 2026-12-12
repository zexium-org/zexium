#pragma once
#include <string>

namespace zexium::Features::About {

/// バージョン情報画面の状態。表示する版と開発コード名。
struct State {
    std::string version;
    std::string codename;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return "version=" + version + " codename=" + codename; }
};

} // namespace zexium::Features::About
