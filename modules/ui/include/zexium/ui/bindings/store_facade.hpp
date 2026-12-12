#pragma once
#include <QObject>
#include <utility>
#include <vector>
#include <zexium/tca/observation.hpp>

namespace zexium::UI {

/// 機能ごとの薄い QObject（PLAN §9）の基底。Store の購読を保持し、破棄時に解除する。ロジックを持たない。
/// 派生クラスは状態の射影を Q_PROPERTY で公開し、Action ごとに Q_INVOKABLE を 1 つ持つ。150 行以内。
class StoreFacade : public QObject {
    Q_OBJECT

  protected:
    explicit StoreFacade(QObject *parent = nullptr) : QObject(parent) {}
    void retain(Tca::Subscription subscription) { m_subscriptions.push_back(std::move(subscription)); }

  private:
    std::vector<Tca::Subscription> m_subscriptions;
};

} // namespace zexium::UI
