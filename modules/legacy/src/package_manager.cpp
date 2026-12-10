#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QTimer>
#include <QXmlStreamReader>
#include <zexium/core/version.hpp>
#include <zexium/legacy/package_manager.hpp>
#include <zexium/legacy/settings_manager.hpp>

namespace zexium::Core {

namespace {
QString getInstalledPackagesPath() {
    const QString path = QCoreApplication::applicationDirPath() + QStringLiteral("/repos");
    QDir().mkpath(path);
    return path + QStringLiteral("/installed.json");
}

int compareVersions(const QString &v1, const QString &v2) {
    if (v1 == v2)
        return 0;

    auto sanitize = [](QString v) {
        if (v.startsWith('v'))
            v.remove(0, 1);
        return v;
    };

    QStringList parts1 = sanitize(v1).split('.');
    QStringList parts2 = sanitize(v2).split('.');

    int i = 0;
    while (i < parts1.size() && i < parts2.size()) {
        bool ok1, ok2;
        int num1 = parts1[i].toInt(&ok1);
        int num2 = parts2[i].toInt(&ok2);

        if (ok1 && ok2) {
            if (num1 < num2)
                return -1;
            if (num1 > num2)
                return 1;
        } else {
            if (parts1[i] < parts2[i])
                return -1;
            if (parts1[i] > parts2[i])
                return 1;
        }
        i++;
    }

    if (parts1.size() > parts2.size())
        return 1;
    if (parts1.size() < parts2.size())
        return -1;

    return 0;
}

QVariantMap loadInstalledPackagesFromFile() {
    const QString installedPath = getInstalledPackagesPath();
    QFile file(installedPath);
    QVariantMap installed;
    if (file.open(QIODevice::ReadOnly)) {
        installed = QJsonDocument::fromJson(file.readAll()).object().toVariantMap();
        file.close();
    }
    return installed;
}

QString parseLatestVersionFromXml(const QByteArray &data) {
    QString latest;
    QXmlStreamReader xml(data);
    while (!xml.atEnd()) {
        if (xml.isStartElement() && (xml.name() == QStringLiteral("item") || xml.name() == QStringLiteral("entry"))) {
            while (xml.readNextStartElement()) {
                if (xml.name() == QStringLiteral("title")) {
                    latest = xml.readElementText().trimmed();
                } else {
                    xml.skipCurrentElement();
                }
                if (!latest.isEmpty())
                    break;
            }
            break;
        }
        xml.readNext();
    }
    return latest;
}
} // namespace

PackageManager &PackageManager::instance() {
    static PackageManager instance;
    return instance;
}

PackageManager::PackageManager(QObject *parent) : QObject(parent) {
    m_statusText = tr("待機中");
    m_networkManager = new QNetworkAccessManager(this);
    QTimer::singleShot(0, this, [this]() { loadCachedPackages(); });
}

void PackageManager::setBusy(bool busy) {
    if (m_isBusy == busy)
        return;
    m_isBusy = busy;
    emit isBusyChanged();
}

void PackageManager::setStatus(const QString &status) {
    if (m_statusText == status)
        return;
    m_statusText = status;
    emit statusTextChanged();
}

void PackageManager::setProgress(double p) {
    if (m_progress == p)
        return;
    m_progress = p;
    emit progressChanged();
}

void PackageManager::setHasUpdatesAvailable(bool available) {
    if (m_hasUpdatesAvailable == available)
        return;
    m_hasUpdatesAvailable = available;
    emit hasUpdatesAvailableChanged();
}

void PackageManager::loadCachedPackages() {
    const QString repoPath = QCoreApplication::applicationDirPath() + QStringLiteral("/repos");
    QDir dir(repoPath);
    if (!dir.exists())
        return;

    m_packageList.clear();
    QVariantMap installed = loadInstalledPackagesFromFile();

    const QStringList files = dir.entryList({QStringLiteral("*.json")}, QDir::Files);
    for (const QString &fileName : files) {
        if (fileName == QStringLiteral("installed.json"))
            continue;

        QFile file(dir.absoluteFilePath(fileName));
        if (!file.open(QIODevice::ReadOnly))
            continue;

        QJsonDocument doc = QJsonDocument::fromJson(file.readAll());
        if (doc.isObject()) {
            QJsonArray packages = doc.object().value(QStringLiteral("packages")).toArray();
            for (const auto &pVal : packages) {
                QVariantMap p = pVal.toObject().toVariantMap();
                const QString id = p.value(QStringLiteral("id")).toString();

                if (id == QStringLiteral("org.zexium.app")) {
                    p[QStringLiteral("installed_version")] = QString::fromUtf8(zexium::VERSION_STRING);
                    p[QStringLiteral("latest_version")] = QString::fromUtf8(zexium::VERSION_STRING);
                } else if (installed.contains(id)) {
                    p[QStringLiteral("installed_version")] = installed.value(id).toMap().value(QStringLiteral("version"));
                }

                if (id != QStringLiteral("org.zexium.app")) {
                    const QString feedUrl = p.value(QStringLiteral("release_feed")).toString();
                    if (!feedUrl.isEmpty()) {
                        const QString feedFileName = QStringLiteral("feed_") + QString::fromLatin1(QCryptographicHash::hash(feedUrl.toUtf8(), QCryptographicHash::Sha1).toHex()) + QStringLiteral(".xml");
                        QFile feedFile(repoPath + QStringLiteral("/") + feedFileName);
                        if (feedFile.open(QIODevice::ReadOnly)) {
                            p[QStringLiteral("latest_version")] = parseLatestVersionFromXml(feedFile.readAll());
                            feedFile.close();
                        }
                    }
                }

                m_packageList.append(p);
            }
        }
    }
    emit packageListChanged();

    bool anyUpdates = false;
    for (const auto &p : m_packageList) {
        const QVariantMap item = p.toMap();
        const QString instVer = item.value(QStringLiteral("installed_version")).toString();
        const QString latVer = item.value(QStringLiteral("latest_version")).toString();
        if (!instVer.isEmpty() && !latVer.isEmpty() && compareVersions(latVer, instVer) > 0) {
            anyUpdates = true;
            break;
        }
    }
    setHasUpdatesAvailable(anyUpdates);

    setStatus(tr("キャッシュからパッケージをロードしました（更新を確認するには「同期」を押してください）"));
}

QStringList PackageManager::repositories() const { return SettingsManager::instance().value(QStringLiteral("packageRepositoryUrls")).toStringList(); }

void PackageManager::addRepository(const QString &url) {
    QStringList repos = repositories();
    if (!url.isEmpty() && !repos.contains(url)) {
        repos.append(url);
        SettingsManager::instance().setValue(QStringLiteral("packageRepositoryUrls"), repos);
        emit repositoriesChanged();
    }
}

void PackageManager::removeRepository(const QString &url) {
    QStringList repos = repositories();
    if (repos.removeOne(url)) {
        SettingsManager::instance().setValue(QStringLiteral("packageRepositoryUrls"), repos);
        emit repositoriesChanged();
    }
}

void PackageManager::refreshRepositories() {
    if (m_isBusy)
        return;
    setBusy(true);
    m_packageList.clear();
    emit packageListChanged();

    QVariantMap installed = loadInstalledPackagesFromFile();
    installed.insert(QStringLiteral("org.zexium.app"), QVariantMap{{QStringLiteral("version"), QString::fromUtf8(zexium::VERSION_STRING)}});

    setStatus(tr("リポジトリを同期中..."));
    setProgress(0.0);

    QStringList urls = repositories();
    if (urls.isEmpty()) {
        setBusy(false);
        return;
    }

    m_pendingRequests = urls.size();
    for (const QString &url : urls) {
        QNetworkReply *reply = m_networkManager->get(QNetworkRequest(QUrl(url)));
        connect(reply, &QNetworkReply::finished, this, [this, reply, url, installed]() {
            reply->deleteLater();
            m_pendingRequests--;

            if (reply->error() == QNetworkReply::NoError) {
                const QByteArray data = reply->readAll();

                const QString repoPath = QCoreApplication::applicationDirPath() + QStringLiteral("/repos");
                QDir().mkpath(repoPath);

                const QString fileName = QString::fromLatin1(QCryptographicHash::hash(url.toUtf8(), QCryptographicHash::Sha1).toHex()) + QStringLiteral(".json");
                QFile file(repoPath + QStringLiteral("/") + fileName);
                if (file.open(QIODevice::WriteOnly)) {
                    file.write(data);
                    file.close();
                }

                QJsonDocument doc = QJsonDocument::fromJson(data);
                if (doc.isObject()) {
                    QJsonArray packages = doc.object().value("packages").toArray();
                    for (const auto &pVal : packages) {
                        QVariantMap p = pVal.toObject().toVariantMap();
                        const QString id = p.value("id").toString();

                        if (id == QStringLiteral("org.zexium.app")) {
                            p["installed_version"] = QString::fromUtf8(zexium::VERSION_STRING);
                        } else if (installed.contains(id)) {
                            p["installed_version"] = installed.value(id).toMap().value("version");
                        }

                        if (p.contains(QStringLiteral("version"))) {
                            QString jsonVer = p.value(QStringLiteral("version")).toString();
                            if (id == QStringLiteral("org.zexium.app") && compareVersions(jsonVer, QString::fromUtf8(zexium::VERSION_STRING)) <= 0) {
                                p[QStringLiteral("latest_version")] = QString::fromUtf8(zexium::VERSION_STRING);
                            } else {
                                p[QStringLiteral("latest_version")] = jsonVer;
                            }
                        }

                        const QString feedUrl = p.value("release_feed").toString();

                        if (!feedUrl.isEmpty()) {
                            QNetworkReply *rssReply = m_networkManager->get(QNetworkRequest(QUrl(feedUrl)));
                            m_pendingRequests++;
                            connect(rssReply, &QNetworkReply::finished, this, [this, rssReply, id, feedUrl]() {
                                rssReply->deleteLater();
                                m_pendingRequests--;

                                if (rssReply->error() == QNetworkReply::NoError) {
                                    const QByteArray rssData = rssReply->readAll();
                                    const QString repoPath = QCoreApplication::applicationDirPath() + QStringLiteral("/repos");
                                    const QString feedFileName = QStringLiteral("feed_") + QString::fromLatin1(QCryptographicHash::hash(feedUrl.toUtf8(), QCryptographicHash::Sha1).toHex()) + QStringLiteral(".xml");
                                    QFile feedFile(repoPath + QStringLiteral("/") + feedFileName);
                                    if (feedFile.open(QIODevice::WriteOnly)) {
                                        feedFile.write(rssData);
                                        feedFile.close();
                                    }

                                    QString latest = parseLatestVersionFromXml(rssData);
                                    if (!latest.isEmpty()) {
                                        updatePackageLatestVersion(id, latest);
                                    }
                                }

                                if (m_pendingRequests <= 0) {
                                    setBusy(false);
                                    setProgress(1.0);
                                    setStatus(tr("同期完了"));
                                    emit repositoryRefreshed();
                                    emit packageListChanged();

                                    bool anyUpdates = false;
                                    for (const auto &p : m_packageList) {
                                        const QVariantMap item = p.toMap();
                                        const QString instVer = item.value(QStringLiteral("installed_version")).toString();
                                        const QString latVer = item.value(QStringLiteral("latest_version")).toString();
                                        if (!instVer.isEmpty() && !latVer.isEmpty() && compareVersions(latVer, instVer) > 0) {
                                            anyUpdates = true;
                                            break;
                                        }
                                    }
                                    setHasUpdatesAvailable(anyUpdates);
                                }
                            });
                        }
                        m_packageList.append(p);
                    }
                    emit packageListChanged();
                }
            }

            if (m_pendingRequests <= 0) {
                setProgress(1.0);
                setStatus(tr("同期完了"));
                setBusy(false);
                emit repositoryRefreshed();
                emit packageListChanged();
            } else {
                QStringList urls = repositories();
                if (urls.size() > 0)
                    setProgress(1.0 - (double)m_pendingRequests / urls.size());
            }
        });
    }
}

void PackageManager::updatePackageLatestVersion(const QString &id, const QString &version) {
    for (int i = 0; i < m_packageList.size(); ++i) {
        QVariantMap item = m_packageList[i].toMap();
        if (item.value(QStringLiteral("id")).toString() == id) {
            QString latest = version;

            if (latest.startsWith('v'))
                latest.remove(0, 1);

            if (id == QStringLiteral("org.zexium.app") && compareVersions(latest, QString::fromUtf8(zexium::VERSION_STRING)) <= 0) {
                latest = QString::fromUtf8(zexium::VERSION_STRING);
            }

            if (item.value(QStringLiteral("latest_version")).toString() != latest || latest.isEmpty()) {
                item[QStringLiteral("latest_version")] = latest;
                m_packageList[i] = item;
                emit packageListChanged();
            }
            break;
        }
    }
}

void PackageManager::fetchAssets(const QString &packageId) {
    if (m_isBusy)
        return;

    QVariantMap pkg;
    for (const auto &p : std::as_const(m_packageList)) {
        if (p.toMap().value(QStringLiteral("id")).toString() == packageId) {
            pkg = p.toMap();
            break;
        }
    }

    if (pkg.isEmpty()) {
        emit errorOccurred(tr("パッケージが見つかりません: %1").arg(packageId));
        return;
    }

    QString repoUrl = pkg.value(QStringLiteral("repository_url")).toString();

    if (repoUrl.isEmpty()) {
        QString feed = pkg.value(QStringLiteral("release_feed")).toString();
        if (!feed.isEmpty()) {
            int idx = feed.indexOf(QStringLiteral("/releases"));
            if (idx != -1) {
                repoUrl = feed.left(idx);
            }
        }
    }

    if (repoUrl.isEmpty()) {
        emit errorOccurred(tr("パッケージのリポジトリURLを特定できません。"));
        return;
    }

    setBusy(true);
    setStatus(tr("利用可能なファイルを検索中..."));

    QUrl apiUrl;
    bool isGitHub = repoUrl.contains(QStringLiteral("github.com"));
    bool isCodeberg = repoUrl.contains(QStringLiteral("codeberg.org"));

    QString path = QUrl(repoUrl).path();
    if (path.startsWith('/'))
        path.remove(0, 1);
    QStringList parts = path.split('/');
    if (parts.size() < 2) {
        setBusy(false);
        emit errorOccurred(tr("リポジトリURLの形式が正しくありません。"));
        return;
    }
    QString owner = parts[0];
    QString repo = parts[1];
    if (repo.endsWith(".git"))
        repo.remove(repo.size() - 4, 4);

    if (isGitHub) {
        apiUrl = QStringLiteral("https://api.github.com/repos/%1/%2/releases/latest").arg(owner, repo);
    } else if (isCodeberg) {
        apiUrl = QStringLiteral("https://codeberg.org/api/v1/repos/%1/%2/releases?limit=1").arg(owner, repo);
    } else {
        setBusy(false);
        emit errorOccurred(tr("サポートされていないリポジトリホストです。"));
        return;
    }

    QNetworkReply *reply = m_networkManager->get(QNetworkRequest(apiUrl));
    connect(reply, &QNetworkReply::finished, this, [this, reply, packageId]() {
        reply->deleteLater();
        setBusy(false);

        if (reply->error() != QNetworkReply::NoError) {
            emit errorOccurred(tr("リリース情報の取得に失敗しました (%1): %2").arg(packageId, reply->errorString()));
            return;
        }

        QJsonDocument doc = QJsonDocument::fromJson(reply->readAll());
        QVariantList assetsList;

        QJsonObject releaseObj;
        if (doc.isArray() && !doc.array().isEmpty()) {
            releaseObj = doc.array().at(0).toObject();
        } else if (doc.isObject()) {
            releaseObj = doc.object();
        }

        if (!releaseObj.isEmpty()) {
            const QString body = releaseObj.value(QStringLiteral("body")).toString();
            QString author;
            QJsonObject authorObj = releaseObj.value(QStringLiteral("author")).toObject();
            author = authorObj.value(QStringLiteral("login")).toString();
            if (author.isEmpty())
                author = authorObj.value(QStringLiteral("username")).toString();

            for (int i = 0; i < m_packageList.size(); ++i) {
                QVariantMap item = m_packageList[i].toMap();
                if (item.value(QStringLiteral("id")).toString() == packageId) {
                    if (!author.isEmpty())
                        item[QStringLiteral("author")] = author;
                    if (!body.isEmpty())
                        item[QStringLiteral("description")] = body.left(200).trimmed() + (body.size() > 200 ? QStringLiteral("...") : QStringLiteral(""));

                    m_packageList[i] = item;
                    emit packageListChanged();
                    break;
                }
            }

            QJsonArray assetsArr = releaseObj.value(QStringLiteral("assets")).toArray();
            for (const auto &aVal : assetsArr) {
                QJsonObject aObj = aVal.toObject();
                QVariantMap asset;
                asset[QStringLiteral("name")] = aObj.value(QStringLiteral("name")).toString();
                asset[QStringLiteral("size")] = aObj.value(QStringLiteral("size")).toVariant();
                asset[QStringLiteral("url")] = aObj.value(QStringLiteral("browser_download_url")).toString();
                assetsList.append(asset);
            }
        }

        if (assetsList.isEmpty()) {
            emit errorOccurred(tr("ダウンロード可能なファイルが見つかりませんでした。"));
        } else {
            emit assetsReady(packageId, assetsList);
        }
    });
}

void PackageManager::installPackage(const QString &packageId, const QString &assetUrl) {
    if (m_isBusy)
        return;

    QVariantMap pkg;
    for (const auto &p : std::as_const(m_packageList)) {
        if (p.toMap().value(QStringLiteral("id")).toString() == packageId) {
            pkg = p.toMap();
            break;
        }
    }

    if (pkg.isEmpty()) {
        emit errorOccurred(tr("パッケージが見つかりません: %1").arg(packageId));
        return;
    }

    if (assetUrl.isEmpty()) {
        emit errorOccurred(tr("ダウンロードURLが指定されていません。アセット情報を取得してください。"));
        return;
    }

    const QString versionToInstall = pkg.value(QStringLiteral("latest_version")).toString();
    const QString downloadUrl = assetUrl;

    setBusy(true);
    setStatus(tr("パッケージのインストール中: %1").arg(packageId));
    setProgress(0.0);

    QTimer::singleShot(1500, this, [this, packageId, versionToInstall, downloadUrl]() {
        setProgress(1.0);
        setStatus(tr("インストール完了: %1").arg(packageId));
        setBusy(false);

        QVariantMap installed = loadInstalledPackagesFromFile();
        QVariantMap info;
        info[QStringLiteral("version")] = versionToInstall;
        installed[packageId] = info;

        if (packageId == QStringLiteral("org.zexium.app")) {
            emit selfUpdateAvailable(versionToInstall, downloadUrl);
            setStatus(tr("zexiumのアップデートがダウンロード可能です。再起動して適用してください。"));
            return;
        }

        QFile file(getInstalledPackagesPath());
        if (file.open(QIODevice::WriteOnly)) {
            file.write(QJsonDocument::fromVariant(installed).toJson());
            file.close();
        }

        emit packageInstalled(packageId);

        bool anyUpdates = false;
        for (int i = 0; i < m_packageList.size(); ++i) {
            QVariantMap item = m_packageList[i].toMap();
            if (item.value("id").toString() == packageId) {
                item[QStringLiteral("installed_version")] = versionToInstall;
                m_packageList[i] = item;
                emit packageListChanged();
            }
            const QString installedVer = item.value(QStringLiteral("installed_version")).toString();
            const QString latestVer = item.value(QStringLiteral("latest_version")).toString();
            if (!installedVer.isEmpty() && !latestVer.isEmpty() && compareVersions(latestVer, installedVer) > 0) {
                anyUpdates = true;
            }
        }
        setHasUpdatesAvailable(anyUpdates);
    });
}

void PackageManager::removePackage(const QString &packageId) {
    if (m_isBusy || packageId == QStringLiteral("org.zexium.app"))
        return;

    setBusy(true);
    setStatus(tr("パッケージを削除中: %1").arg(packageId));

    QTimer::singleShot(500, this, [this, packageId]() {
        QVariantMap installed = loadInstalledPackagesFromFile();
        if (installed.remove(packageId)) {
            QFile file(getInstalledPackagesPath());
            if (file.open(QIODevice::WriteOnly)) {
                file.write(QJsonDocument::fromVariant(installed).toJson());
                file.close();
            }
        }

        for (int i = 0; i < m_packageList.size(); ++i) {
            QVariantMap item = m_packageList[i].toMap();
            if (item.value(QStringLiteral("id")).toString() == packageId) {
                item.remove(QStringLiteral("installed_version"));
                m_packageList[i] = item;
                emit packageListChanged();
                break;
            }
        }

        setBusy(false);
        setStatus(tr("削除完了: %1").arg(packageId));
        emit packageRemoved(packageId);
    });
}

QVariantList PackageManager::searchPackages(const QString &query) const {
    if (query.isEmpty())
        return m_packageList;
    QVariantList filtered;
    for (const auto &p : m_packageList) {
        QVariantMap map = p.toMap();
        if (map.value("display_name").toString().contains(query, Qt::CaseInsensitive) || map.value("id").toString().contains(query, Qt::CaseInsensitive)) {
            filtered.append(p);
        }
    }
    return filtered;
}

QVariantList PackageManager::getInstalledPackages() const {
    QVariantList list;
    QVariantMap installed = loadInstalledPackagesFromFile();

    installed.insert(QStringLiteral("org.zexium.app"), QVariantMap{{QStringLiteral("version"), QString::fromUtf8(zexium::VERSION_STRING)}});

    for (auto it = installed.begin(); it != installed.end(); ++it) {
        QVariantMap pkg;
        pkg.insert(QStringLiteral("id"), it.key());
        pkg.insert(QStringLiteral("version"), it.value().toMap().value(QStringLiteral("version")));
        list.append(pkg);
    }
    return list;
}

void PackageManager::upgradeAllPackages() {
    if (m_isBusy)
        return;

    m_upgradeQueue.clear();
    for (const auto &p : m_packageList) {
        const QVariantMap item = p.toMap();
        const QString installedVer = item.value(QStringLiteral("installed_version")).toString();
        const QString latestVer = item.value(QStringLiteral("latest_version")).toString();
        if (!installedVer.isEmpty() && !latestVer.isEmpty() && compareVersions(latestVer, installedVer) > 0) {
            m_upgradeQueue.enqueue(item.value(QStringLiteral("id")).toString());
        }
    }

    if (m_upgradeQueue.isEmpty()) {
        setStatus(tr("アップグレード可能なパッケージはありません。"));
        return;
    }

    setBusy(true);
    setStatus(tr("すべてのパッケージをアップグレード中..."));
    processUpgradeQueue();
}

void PackageManager::processUpgradeQueue() {
    if (m_upgradeQueue.isEmpty()) {
        setBusy(false);
        setStatus(tr("すべてのアップグレードが完了しました"));
        setHasUpdatesAvailable(false);
        return;
    }

    QString nextPackageId = m_upgradeQueue.dequeue();
    setStatus(tr("パッケージをアップグレード中: %1").arg(nextPackageId));
    installPackage(nextPackageId);
}

} // namespace zexium::Core
