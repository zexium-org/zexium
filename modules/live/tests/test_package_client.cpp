#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>
#include <zexium/live/qt/package_client.hpp>

using namespace zexium;

class TestPackageClient : public QObject {
    Q_OBJECT

  private slots:
    void installRecordsAndRemoveForgets() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        const auto client = LiveQt::makePackageClient(directory.path());

        QVERIFY(client.install("org.example.a", "1.2.0", "https://dl/a.zip"));
        QVERIFY(client.install("org.example.b", "0.1.0", ""));
        QVERIFY(client.install("org.example.a", "1.3.0", ""));
        auto installed = client.loadInstalled();
        QVERIFY(installed.has_value());
        QCOMPARE(installed->size(), std::size_t{2});

        QVERIFY(client.remove("org.example.a"));
        QVERIFY(client.remove("org.example.unknown"));
        installed = client.loadInstalled();
        QVERIFY(installed.has_value());
        QCOMPARE(installed->size(), std::size_t{1});
        QCOMPARE(QString::fromStdString(installed->front().id), QStringLiteral("org.example.b"));
    }

    void installingTheAppRecordsNothing() {
        QTemporaryDir directory;
        const auto client = LiveQt::makePackageClient(directory.path());
        QVERIFY(client.install("org.zexium.app", "9.9.9", "https://dl/app"));
        const auto installed = client.loadInstalled();
        QVERIFY(installed.has_value());
        QVERIFY(installed->empty());
    }

    void loadCacheReadsIndexFeedAndInstalled() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        QFile index(directory.filePath(QStringLiteral("abc.json")));
        QVERIFY(index.open(QIODevice::WriteOnly));
        index.write(R"({"packages":[{"id":"org.example.a","display_name":"A","type":"effect","version":"1.0.0","release_feed":"https://example.org/a/releases.atom"}]})");
        index.close();
        const QByteArray feedUrl = "https://example.org/a/releases.atom";
        const QString feedName = QStringLiteral("feed_") + QString::fromLatin1(QCryptographicHash::hash(feedUrl, QCryptographicHash::Sha1).toHex()) + QStringLiteral(".xml");
        QFile feed(directory.filePath(feedName));
        QVERIFY(feed.open(QIODevice::WriteOnly));
        feed.write("<feed><entry><title>v1.1.0</title></entry></feed>");
        feed.close();

        const auto client = LiveQt::makePackageClient(directory.path());
        QVERIFY(client.install("org.example.a", "1.0.0", ""));
        const auto cache = client.loadCache();
        QVERIFY(cache.has_value());
        QCOMPARE(cache->first.size(), std::size_t{1});
        QCOMPARE(QString::fromStdString(cache->first.front().displayName), QStringLiteral("A"));
        QCOMPARE(QString::fromStdString(cache->first.front().indexVersion), QStringLiteral("1.0.0"));
        QCOMPARE(QString::fromStdString(cache->first.front().feedVersion), QStringLiteral("v1.1.0"));
        QCOMPARE(cache->second.size(), std::size_t{1});
    }

    void releaseOfAnUnsupportedHostIsRejected() {
        QTemporaryDir directory;
        const auto client = LiveQt::makePackageClient(directory.path());
        const auto release = client.fetchRelease("https://example.org/owner/repo");
        QVERIFY(!release.has_value());
        QCOMPARE(release.error().kind, Clients::PackageError::Kind::unsupportedHost);
        QVERIFY(!client.fetchRelease("https://github.com/only-owner").has_value());
    }
};

QTEST_MAIN(TestPackageClient)
#include "test_package_client.moc"
