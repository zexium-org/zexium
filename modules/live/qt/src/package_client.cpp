#include <QByteArray>
#include <QCryptographicHash>
#include <QDir>
#include <QEventLoop>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QStringList>
#include <QUrl>
#include <QXmlStreamReader>
#include <algorithm>
#include <expected>
#include <memory>
#include <utility>
#include <zexium/live/qt/package_client.hpp>

namespace zexium::LiveQt {

namespace {

using Clients::InstalledPackage;
using Clients::PackageEntry;
using Clients::PackageError;
using Clients::ReleaseInfo;
template <class T> using Result = std::expected<T, PackageError>;

constexpr auto kInstalledFileName = "installed.json";
constexpr auto kAppPackageId = "org.zexium.app";

[[nodiscard]] auto toStd(const QString &text) -> std::string { return text.toStdString(); }

[[nodiscard]] auto failure(PackageError::Kind kind, const QString &detail) -> std::unexpected<PackageError> { return std::unexpected{PackageError{kind, toStd(detail)}}; }

[[nodiscard]] auto sha1Hex(const QString &text) -> QString { return QString::fromLatin1(QCryptographicHash::hash(text.toUtf8(), QCryptographicHash::Sha1).toHex()); }

[[nodiscard]] auto readFile(const QString &path) -> QByteArray {
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray{};
}

[[nodiscard]] auto writeFile(const QString &path, const QByteArray &data) -> Result<void> {
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly) || file.write(data) != data.size())
        return failure(PackageError::Kind::ioFailed, path);
    return {};
}

/// url を取得する。ネストしたイベントループで完了を待つ。QNetworkAccessManager は呼び出しスレッドに属し、戻る前に破棄される。
[[nodiscard]] auto blockingGet(const QUrl &url) -> Result<QByteArray> {
    QNetworkAccessManager manager;
    QEventLoop loop;
    std::unique_ptr<QNetworkReply> reply{manager.get(QNetworkRequest(url))};
    QObject::connect(reply.get(), &QNetworkReply::finished, &loop, &QEventLoop::quit);
    loop.exec();
    if (reply->error() != QNetworkReply::NoError)
        return failure(PackageError::Kind::network, reply->errorString());
    return reply->readAll();
}

/// RSS の item または Atom の entry の先頭の title。無ければ空。
[[nodiscard]] auto latestVersionFromFeed(const QByteArray &data) -> std::string {
    QXmlStreamReader xml(data);
    while (!xml.atEnd()) {
        if (xml.isStartElement() && (xml.name() == QStringLiteral("item") || xml.name() == QStringLiteral("entry"))) {
            while (xml.readNextStartElement()) {
                if (xml.name() == QStringLiteral("title"))
                    return toStd(xml.readElementText().trimmed());
                xml.skipCurrentElement();
            }
            return {};
        }
        xml.readNext();
    }
    return {};
}

[[nodiscard]] auto feedCachePath(const QDir &directory, const QString &feedUrl) -> QString { return directory.absoluteFilePath(QStringLiteral("feed_") + sha1Hex(feedUrl) + QStringLiteral(".xml")); }

[[nodiscard]] auto entriesFromIndex(const QByteArray &data) -> std::vector<PackageEntry> {
    std::vector<PackageEntry> entries;
    const QJsonDocument document = QJsonDocument::fromJson(data);
    if (!document.isObject())
        return entries;
    for (const QJsonValue &value : document.object().value(QStringLiteral("packages")).toArray()) {
        const QJsonObject object = value.toObject();
        const auto text = [&object](const char *key) { return toStd(object.value(QLatin1String(key)).toString()); };
        entries.push_back(PackageEntry{.id = text("id"),
                                       .displayName = text("display_name"),
                                       .type = text("type"),
                                       .description = text("description"),
                                       .author = text("author"),
                                       .releaseFeed = text("release_feed"),
                                       .repositoryUrl = text("repository_url"),
                                       .indexVersion = text("version"),
                                       .feedVersion = {}});
    }
    return entries;
}

[[nodiscard]] auto readInstalled(const QDir &directory) -> std::vector<InstalledPackage> {
    std::vector<InstalledPackage> installed;
    const QJsonObject object = QJsonDocument::fromJson(readFile(directory.absoluteFilePath(QLatin1String(kInstalledFileName)))).object();
    for (auto it = object.begin(); it != object.end(); ++it)
        installed.push_back(InstalledPackage{.id = toStd(it.key()), .version = toStd(it.value().toObject().value(QStringLiteral("version")).toString())});
    return installed;
}

[[nodiscard]] auto writeInstalled(const QDir &directory, const std::vector<InstalledPackage> &installed) -> Result<void> {
    QJsonObject object;
    for (const InstalledPackage &package : installed)
        object.insert(QString::fromStdString(package.id), QJsonObject{{QStringLiteral("version"), QString::fromStdString(package.version)}});
    return writeFile(directory.absoluteFilePath(QLatin1String(kInstalledFileName)), QJsonDocument(object).toJson());
}

/// ホストごとの最新リリース取得 URL。対応は GitHub と Codeberg。
[[nodiscard]] auto releaseApiUrl(const QString &repositoryUrl) -> Result<QUrl> {
    QString path = QUrl(repositoryUrl).path();
    if (path.startsWith(QLatin1Char('/')))
        path.remove(0, 1);
    const QStringList parts = path.split(QLatin1Char('/'));
    if (parts.size() < 2)
        return failure(PackageError::Kind::malformed, repositoryUrl);
    const QString &owner = parts[0];
    QString repo = parts[1];
    if (repo.endsWith(QStringLiteral(".git")))
        repo.chop(4);
    if (repositoryUrl.contains(QStringLiteral("github.com")))
        return QUrl(QStringLiteral("https://api.github.com/repos/%1/%2/releases/latest").arg(owner, repo));
    if (repositoryUrl.contains(QStringLiteral("codeberg.org")))
        return QUrl(QStringLiteral("https://codeberg.org/api/v1/repos/%1/%2/releases?limit=1").arg(owner, repo));
    return failure(PackageError::Kind::unsupportedHost, repositoryUrl);
}

[[nodiscard]] auto releaseFromJson(const QByteArray &data) -> ReleaseInfo {
    const QJsonDocument document = QJsonDocument::fromJson(data);
    QJsonObject release;
    if (document.isArray() && !document.array().isEmpty())
        release = document.array().at(0).toObject();
    else if (document.isObject())
        release = document.object();

    ReleaseInfo info;
    info.body = toStd(release.value(QStringLiteral("body")).toString());
    const QJsonObject author = release.value(QStringLiteral("author")).toObject();
    QString login = author.value(QStringLiteral("login")).toString();
    if (login.isEmpty())
        login = author.value(QStringLiteral("username")).toString();
    info.author = toStd(login);
    for (const QJsonValue &value : release.value(QStringLiteral("assets")).toArray()) {
        const QJsonObject asset = value.toObject();
        info.assets.push_back(
            Clients::PackageAsset{.name = toStd(asset.value(QStringLiteral("name")).toString()), .size = asset.value(QStringLiteral("size")).toVariant().toLongLong(), .url = toStd(asset.value(QStringLiteral("browser_download_url")).toString())});
    }
    return info;
}

/// 索引の 1 件のリリースフィードを取得し、キャッシュへ保存して版を返す。失敗は空（同期全体は止めない）。
[[nodiscard]] auto fetchFeedVersion(const QDir &directory, const std::string &feedUrl) -> std::string {
    const QString url = QString::fromStdString(feedUrl);
    auto data = blockingGet(QUrl(url));
    if (!data)
        return {};
    (void)writeFile(feedCachePath(directory, url), *data);
    return latestVersionFromFeed(*data);
}

} // namespace

auto makePackageClient(QString directoryPath) -> Clients::PackageClient {
    return Clients::PackageClient{
        .loadCache = [directoryPath]() -> Result<std::pair<std::vector<PackageEntry>, std::vector<InstalledPackage>>> {
            const QDir directory(directoryPath);
            std::vector<PackageEntry> entries;
            for (const QString &name : directory.entryList({QStringLiteral("*.json")}, QDir::Files)) {
                if (name == QLatin1String(kInstalledFileName))
                    continue;
                for (PackageEntry &entry : entriesFromIndex(readFile(directory.absoluteFilePath(name)))) {
                    if (entry.id != kAppPackageId && !entry.releaseFeed.empty())
                        entry.feedVersion = latestVersionFromFeed(readFile(feedCachePath(directory, QString::fromStdString(entry.releaseFeed))));
                    entries.push_back(std::move(entry));
                }
            }
            return std::pair{std::move(entries), readInstalled(directory)};
        },
        .fetchRepository = [directoryPath](const std::string &url) -> Result<std::vector<PackageEntry>> {
            const QDir directory(directoryPath);
            directory.mkpath(QStringLiteral("."));
            auto data = blockingGet(QUrl(QString::fromStdString(url)));
            if (!data)
                return std::unexpected{std::move(data).error()};
            (void)writeFile(directory.absoluteFilePath(sha1Hex(QString::fromStdString(url)) + QStringLiteral(".json")), *data);
            std::vector<PackageEntry> entries = entriesFromIndex(*data);
            for (PackageEntry &entry : entries)
                if (!entry.releaseFeed.empty())
                    entry.feedVersion = fetchFeedVersion(directory, entry.releaseFeed);
            return entries;
        },
        .loadInstalled = [directoryPath]() -> Result<std::vector<InstalledPackage>> { return readInstalled(QDir(directoryPath)); },
        .fetchRelease = [](const std::string &repositoryUrl) -> Result<ReleaseInfo> {
            const QString url = QString::fromStdString(repositoryUrl);
            auto api = releaseApiUrl(url);
            if (!api)
                return std::unexpected{std::move(api).error()};
            auto data = blockingGet(*api);
            if (!data)
                return std::unexpected{std::move(data).error()};
            return releaseFromJson(*data);
        },
        .install = [directoryPath](const std::string &id, const std::string &version, const std::string &) -> Result<void> {
            if (id == kAppPackageId)
                return {};
            const QDir directory(directoryPath);
            directory.mkpath(QStringLiteral("."));
            std::vector<InstalledPackage> installed = readInstalled(directory);
            if (const auto entry = std::ranges::find(installed, id, &InstalledPackage::id); entry != installed.end())
                entry->version = version;
            else
                installed.push_back(InstalledPackage{.id = id, .version = version});
            return writeInstalled(directory, installed);
        },
        .remove = [directoryPath](const std::string &id) -> Result<void> {
            const QDir directory(directoryPath);
            std::vector<InstalledPackage> installed = readInstalled(directory);
            if (std::erase_if(installed, [&id](const InstalledPackage &package) { return package.id == id; }) == 0)
                return {};
            return writeInstalled(directory, installed);
        },
    };
}

} // namespace zexium::LiveQt
