#pragma once
#include <string>
#include <variant>
#include <zexium/clients/media_client.hpp>

namespace zexium::Features::Media {

/// ファイルの取り込みが要求された。調査中または調査済みの path は無視し、失敗済みの path は再調査する。
struct ImportRequested {
    std::string path;
    friend auto operator==(const ImportRequested &, const ImportRequested &) -> bool = default;
};
struct AssetRemoved {
    std::string path;
    friend auto operator==(const AssetRemoved &, const AssetRemoved &) -> bool = default;
};
struct ProbeFinished {
    std::string path;
    Clients::MediaInfo info;
    friend auto operator==(const ProbeFinished &, const ProbeFinished &) -> bool = default;
};
struct ProbeFailed {
    std::string path;
    Clients::MediaError error;
    friend auto operator==(const ProbeFailed &, const ProbeFailed &) -> bool = default;
};

using Action = std::variant<ImportRequested, AssetRemoved, ProbeFinished, ProbeFailed>;

} // namespace zexium::Features::Media
