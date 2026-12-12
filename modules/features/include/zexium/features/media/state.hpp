#pragma once
#include <optional>
#include <string>
#include <vector>
#include <zexium/clients/media_client.hpp>

namespace zexium::Features::Media {

/// 取り込んだメディアの調査状態。info と error はちょうど一方だけが値を持つ（probing の間は双方 nullopt）。
struct Asset {
    std::string path{};
    std::optional<Clients::MediaInfo> info{};
    std::optional<Clients::MediaError> error{};

    [[nodiscard]] auto isProbing() const noexcept -> bool { return !info.has_value() && !error.has_value(); }
    friend auto operator==(const Asset &, const Asset &) -> bool = default;
};

struct State {
    std::vector<Asset> assets;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return "assets=" + std::to_string(assets.size()); }
};

/// path のアセット。無ければ nullptr。戻り値は state の変更まで有効。
[[nodiscard]] auto findAsset(const State &state, const std::string &path) -> const Asset *;

} // namespace zexium::Features::Media
