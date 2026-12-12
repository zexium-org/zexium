#pragma once
#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// 実行環境の参照 Client。環境変数、ホームディレクトリ、パス区切り文字を提供する。
/// 呼び出しはブロックしない。Reducer からは呼ばない（PLAN T3）。合成ルートが初期状態の組み立てに使う。
struct EnvironmentClient {
    using Variable = std::function<std::optional<std::string>(std::string_view name)>;
    using HomeDirectory = std::function<std::string()>;

    /// 環境変数 name の値。未設定または空文字列なら std::nullopt。
    Variable variable;
    /// ユーザのホームディレクトリ。
    HomeDirectory homeDirectory;
    /// 環境変数に含まれるパス列の区切り文字（POSIX は ':'、Windows は ';'）。
    char listSeparator = ':';

    [[nodiscard]] static auto testValue() -> EnvironmentClient {
        return EnvironmentClient{.variable = unimplemented<Variable>("EnvironmentClient.variable"), .homeDirectory = unimplemented<HomeDirectory>("EnvironmentClient.homeDirectory"), .listSeparator = ':'};
    }
};

} // namespace zexium::Clients
