#pragma once
#include <cstdint>
#include <expected>
#include <functional>
#include <string>
#include <utility>
#include <vector>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// リポジトリ索引の 1 件。feedVersion はリリースフィードから得た最新版（無ければ空）。
struct PackageEntry {
    std::string id;
    std::string displayName;
    std::string type;
    std::string description;
    std::string author;
    std::string releaseFeed;
    std::string repositoryUrl;
    std::string indexVersion;
    std::string feedVersion;

    friend auto operator==(const PackageEntry &, const PackageEntry &) -> bool = default;
};

struct PackageAsset {
    std::string name;
    std::int64_t size = 0;
    std::string url;

    friend auto operator==(const PackageAsset &, const PackageAsset &) -> bool = default;
};

struct ReleaseInfo {
    std::string author;
    std::string body;
    std::vector<PackageAsset> assets;

    friend auto operator==(const ReleaseInfo &, const ReleaseInfo &) -> bool = default;
};

/// インストール済みパッケージ（id と版）。
struct InstalledPackage {
    std::string id;
    std::string version;

    friend auto operator==(const InstalledPackage &, const InstalledPackage &) -> bool = default;
};

struct PackageError {
    enum class Kind { network, malformed, unsupportedHost, ioFailed };
    Kind kind;
    std::string detail;

    friend auto operator==(const PackageError &, const PackageError &) -> bool = default;
};

/// パッケージ管理 Client。全操作はブロックする。補助スレッドから呼ぶ。
struct PackageClient {
    template <class T> using Result = std::expected<T, PackageError>;
    /// 保存済みの索引（キャッシュ）とインストール済み一覧。ネットワークを使わない。
    using LoadCache = std::function<Result<std::pair<std::vector<PackageEntry>, std::vector<InstalledPackage>>>()>;
    /// 索引とリリースフィードを取得し、キャッシュへ保存する。
    using FetchRepository = std::function<Result<std::vector<PackageEntry>>(const std::string &url)>;
    using LoadInstalled = std::function<Result<std::vector<InstalledPackage>>()>;
    /// repositoryUrl の最新リリース。対応ホストは GitHub と Codeberg。
    using FetchRelease = std::function<Result<ReleaseInfo>(const std::string &repositoryUrl)>;
    /// id の版 version を導入済みとして記録する。assetUrl は空でもよい。
    using Install = std::function<Result<void>(const std::string &id, const std::string &version, const std::string &assetUrl)>;
    using Remove = std::function<Result<void>(const std::string &id)>;

    LoadCache loadCache;
    FetchRepository fetchRepository;
    LoadInstalled loadInstalled;
    FetchRelease fetchRelease;
    Install install;
    Remove remove;

    [[nodiscard]] static auto testValue() -> PackageClient {
        return PackageClient{.loadCache = unimplemented<LoadCache>("PackageClient.loadCache"),
                             .fetchRepository = unimplemented<FetchRepository>("PackageClient.fetchRepository"),
                             .loadInstalled = unimplemented<LoadInstalled>("PackageClient.loadInstalled"),
                             .fetchRelease = unimplemented<FetchRelease>("PackageClient.fetchRelease"),
                             .install = unimplemented<Install>("PackageClient.install"),
                             .remove = unimplemented<Remove>("PackageClient.remove")};
    }
};

} // namespace zexium::Clients
