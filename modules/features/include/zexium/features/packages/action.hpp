#pragma once
#include <string>
#include <variant>
#include <vector>
#include <zexium/clients/package_client.hpp>

namespace zexium::Features::Packages {

/// 保存済みの索引を読み込む（起動時）。
struct CacheLoadRequested {
    friend auto operator==(const CacheLoadRequested &, const CacheLoadRequested &) -> bool = default;
};
struct CacheLoaded {
    std::vector<Clients::PackageEntry> entries;
    std::vector<Clients::InstalledPackage> installed;
    friend auto operator==(const CacheLoaded &, const CacheLoaded &) -> bool = default;
};
struct CacheLoadFailed {
    Clients::PackageError error;
    friend auto operator==(const CacheLoadFailed &, const CacheLoadFailed &) -> bool = default;
};

/// 「同期」が押された。リポジトリ一覧は親（設定の所有者）が RefreshRequested へ変換する。
struct RefreshTapped {
    friend auto operator==(const RefreshTapped &, const RefreshTapped &) -> bool = default;
};
struct RefreshRequested {
    std::vector<std::string> repositories;
    friend auto operator==(const RefreshRequested &, const RefreshRequested &) -> bool = default;
};
struct InstalledLoaded {
    std::vector<Clients::InstalledPackage> installed;
    friend auto operator==(const InstalledLoaded &, const InstalledLoaded &) -> bool = default;
};
struct RepositoryFetched {
    std::vector<Clients::PackageEntry> entries;
    friend auto operator==(const RepositoryFetched &, const RepositoryFetched &) -> bool = default;
};
struct RepositoryFetchFailed {
    std::string url;
    Clients::PackageError error;
    friend auto operator==(const RepositoryFetchFailed &, const RepositoryFetchFailed &) -> bool = default;
};
struct RefreshFinished {
    friend auto operator==(const RefreshFinished &, const RefreshFinished &) -> bool = default;
};

/// リポジトリの追加と削除は設定の変更。親が処理する。
struct AddRepositoryTapped {
    std::string url;
    friend auto operator==(const AddRepositoryTapped &, const AddRepositoryTapped &) -> bool = default;
};
struct RemoveRepositoryTapped {
    std::string url;
    friend auto operator==(const RemoveRepositoryTapped &, const RemoveRepositoryTapped &) -> bool = default;
};

struct AssetsRequested {
    std::string packageId;
    friend auto operator==(const AssetsRequested &, const AssetsRequested &) -> bool = default;
};
struct ReleaseFetched {
    std::string packageId;
    Clients::ReleaseInfo release;
    friend auto operator==(const ReleaseFetched &, const ReleaseFetched &) -> bool = default;
};
struct ReleaseFetchFailed {
    Clients::PackageError error;
    friend auto operator==(const ReleaseFetchFailed &, const ReleaseFetchFailed &) -> bool = default;
};

struct InstallTapped {
    std::string packageId;
    std::string assetUrl;
    friend auto operator==(const InstallTapped &, const InstallTapped &) -> bool = default;
};
struct InstallFinished {
    std::string packageId;
    std::string version;
    std::string assetUrl;
    friend auto operator==(const InstallFinished &, const InstallFinished &) -> bool = default;
};
struct InstallFailed {
    Clients::PackageError error;
    friend auto operator==(const InstallFailed &, const InstallFailed &) -> bool = default;
};

struct RemoveTapped {
    std::string packageId;
    friend auto operator==(const RemoveTapped &, const RemoveTapped &) -> bool = default;
};
struct RemoveFinished {
    std::string packageId;
    friend auto operator==(const RemoveFinished &, const RemoveFinished &) -> bool = default;
};
struct RemoveFailed {
    Clients::PackageError error;
    friend auto operator==(const RemoveFailed &, const RemoveFailed &) -> bool = default;
};

struct UpgradeAllTapped {
    friend auto operator==(const UpgradeAllTapped &, const UpgradeAllTapped &) -> bool = default;
};
struct UpgradeStepFinished {
    std::string packageId;
    std::string version;
    friend auto operator==(const UpgradeStepFinished &, const UpgradeStepFinished &) -> bool = default;
};
struct UpgradeFinished {
    friend auto operator==(const UpgradeFinished &, const UpgradeFinished &) -> bool = default;
};
struct UpgradeFailed {
    Clients::PackageError error;
    friend auto operator==(const UpgradeFailed &, const UpgradeFailed &) -> bool = default;
};

using Action = std::variant<CacheLoadRequested, CacheLoaded, CacheLoadFailed, RefreshTapped, RefreshRequested, InstalledLoaded, RepositoryFetched, RepositoryFetchFailed, RefreshFinished, AddRepositoryTapped, RemoveRepositoryTapped, AssetsRequested,
                            ReleaseFetched, ReleaseFetchFailed, InstallTapped, InstallFinished, InstallFailed, RemoveTapped, RemoveFinished, RemoveFailed, UpgradeAllTapped, UpgradeStepFinished, UpgradeFinished, UpgradeFailed>;

} // namespace zexium::Features::Packages
