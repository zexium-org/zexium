#pragma once
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// パッケージ管理の射影と操作。QML のコンテキストプロパティ PackagesFacade（旧 PackageManager シングルトンを置換）。
class PackagesFacade : public StoreFacade {
    Q_OBJECT
    Q_PROPERTY(QStringList repositories READ repositories NOTIFY repositoriesChanged)
    Q_PROPERTY(bool isBusy READ isBusy NOTIFY isBusyChanged)
    Q_PROPERTY(QVariantList packageList READ packageList NOTIFY packageListChanged)
    Q_PROPERTY(QString statusText READ statusText NOTIFY statusTextChanged)
    Q_PROPERTY(double progress READ progress NOTIFY progressChanged)
    Q_PROPERTY(bool hasUpdatesAvailable READ hasUpdatesAvailable NOTIFY hasUpdatesAvailableChanged)

  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    explicit PackagesFacade(Store store, QObject *parent = nullptr);

    [[nodiscard]] auto repositories() const -> QStringList;
    [[nodiscard]] auto isBusy() const -> bool;
    [[nodiscard]] auto packageList() const -> QVariantList;
    [[nodiscard]] auto statusText() const -> QString;
    [[nodiscard]] auto progress() const -> double;
    [[nodiscard]] auto hasUpdatesAvailable() const -> bool;

    Q_INVOKABLE QVariantList searchPackages(const QString &query) const;
    Q_INVOKABLE void addRepository(const QString &url) const;
    Q_INVOKABLE void removeRepository(const QString &url) const;
    Q_INVOKABLE void refreshRepositories() const;
    Q_INVOKABLE void upgradeAllPackages() const;
    Q_INVOKABLE void installPackage(const QString &id, const QString &assetUrl) const;
    Q_INVOKABLE void removePackage(const QString &id) const;
    Q_INVOKABLE void fetchAssets(const QString &id) const;

  signals:
    void repositoriesChanged();
    void isBusyChanged();
    void packageListChanged();
    void statusTextChanged();
    void progressChanged();
    void hasUpdatesAvailableChanged();
    void errorOccurred(const QString &message);
    void assetsReady(const QString &id, const QVariantList &assets);
    void selfUpdateAvailable(const QString &version, const QString &url);

  private:
    Store m_store;
};

} // namespace zexium::UI
