#pragma once
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include <zexium/clients/package_client.hpp>

namespace zexium::Features::Packages {

/// アプリケーション自身を表すパッケージ ID。導入済み版は常に実行中の版。
inline constexpr std::string_view kAppPackageId = "org.zexium.app";

struct Package {
    std::string id{};
    std::string displayName{};
    std::string type{};
    std::string description{};
    std::string author{};
    std::string releaseFeed{};
    std::string repositoryUrl{};
    /// 空なら未導入。
    std::string installedVersion{};
    /// 空なら不明。
    std::string latestVersion{};

    friend auto operator==(const Package &, const Package &) -> bool = default;
};

/// 画面に表示する状況。文言は View 層が割り当てる。subject は対象のパッケージ ID（無ければ空）。
enum class Status { idle, loadedFromCache, syncing, synced, searchingAssets, installing, installed, selfUpdateReady, removing, removed, upgrading, nothingToUpgrade, upgraded };

struct Failure {
    enum class Kind { packageNotFound, missingAssetUrl, unidentifiableRepository, noAssets, client };
    Kind kind = Kind::client;
    /// client のとき、Client の失敗の種類。
    std::optional<Clients::PackageError::Kind> clientKind{};
    std::string detail{};

    friend auto operator==(const Failure &, const Failure &) -> bool = default;
};

/// ダウンロード対象の選択待ち。
struct AssetChoice {
    std::string packageId;
    std::vector<Clients::PackageAsset> assets;

    friend auto operator==(const AssetChoice &, const AssetChoice &) -> bool = default;
};

struct SelfUpdate {
    std::string version;
    std::string downloadUrl;

    friend auto operator==(const SelfUpdate &, const SelfUpdate &) -> bool = default;
};

struct State {
    std::vector<Package> packages;
    std::vector<Clients::InstalledPackage> installed;
    bool isBusy = false;
    Status status = Status::idle;
    std::string statusSubject;
    /// 0.0 から 1.0。
    double progress = 0.0;
    bool hasUpdatesAvailable = false;
    int repositoriesTotal = 0;
    int repositoriesDone = 0;
    std::optional<AssetChoice> assetChoice{};
    std::optional<Failure> failure{};
    std::optional<SelfUpdate> selfUpdate{};

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string {
        return "packages=" + std::to_string(packages.size()) + " busy=" + (isBusy ? "true" : "false") + " status=" + std::to_string(static_cast<int>(status)) + " updates=" + (hasUpdatesAvailable ? "true" : "false");
    }
};

/// 版文字列の比較。先頭の 'v' を無視し、'.' 区切りの各要素を数値（数値でなければ文字列）で比べる。a < b なら負、等しければ 0、a > b なら正。
[[nodiscard]] auto compareVersions(std::string_view a, std::string_view b) -> int;

/// 導入済みで、より新しい版が存在するか。
[[nodiscard]] auto hasUpdate(const Package &package) -> bool;

/// 表示名または ID に query を含む（ASCII の大文字小文字を区別しない）パッケージ。query が空なら全件。戻り値は state の変更まで有効。
[[nodiscard]] auto searchPackages(const State &state, std::string_view query) -> std::vector<const Package *>;

} // namespace zexium::Features::Packages
