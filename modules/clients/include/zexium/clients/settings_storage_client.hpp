#pragma once
#include <expected>
#include <functional>
#include <string>
#include <zexium/clients/setting_value.hpp>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

struct SettingsStorageError {
    enum class Kind { ioFailed, malformed };
    Kind kind;
    std::string detail;

    friend auto operator==(const SettingsStorageError &, const SettingsStorageError &) -> bool = default;
};

/// 設定の永続化 Client。両操作はブロックする。補助スレッド（Effect::run）から呼ぶ。
/// Reducer は失敗を `…Failed` Action として処理する（PLAN §14 2-06）。
struct SettingsStorageClient {
    using Result = std::expected<SettingObject, SettingsStorageError>;
    using Load = std::function<Result()>;
    using Save = std::function<std::expected<void, SettingsStorageError>(const SettingObject &)>;

    /// 保存済み設定を読む。保存先が存在しなければ空の SettingObject を返す。
    Load load;
    /// 設定全体を原子的に置換して保存する。
    Save save;

    [[nodiscard]] static auto testValue() -> SettingsStorageClient { return SettingsStorageClient{.load = unimplemented<Load>("SettingsStorageClient.load"), .save = unimplemented<Save>("SettingsStorageClient.save")}; }
};

} // namespace zexium::Clients
