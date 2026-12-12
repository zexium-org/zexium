#pragma once
#include <expected>
#include <string>
#include <utility>
#include <vector>
#include <zexium/clients/settings_storage_client.hpp>

namespace zexium::Features::Testing {

/// 保存内容を記録する SettingsStorageClient。load は未実装（呼ばれたら異常終了）。failure が真の間、save は失敗を返す。
struct StorageProbe {
    std::vector<Clients::SettingObject> saved;
    bool failing = false;

    [[nodiscard]] auto client() -> Clients::SettingsStorageClient {
        auto storage = Clients::SettingsStorageClient::testValue();
        storage.save = [this](const Clients::SettingObject &values) -> std::expected<void, Clients::SettingsStorageError> {
            saved.push_back(values);
            if (failing)
                return std::unexpected{Clients::SettingsStorageError{.kind = Clients::SettingsStorageError::Kind::ioFailed, .detail = "disk full"}};
            return {};
        };
        return storage;
    }
};

struct Failures {
    std::vector<std::string> messages;
    [[nodiscard]] auto handler() {
        return [this](const std::string &message) { messages.push_back(message); };
    }
};

} // namespace zexium::Features::Testing
