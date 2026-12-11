#include <QCoreApplication>
#include <QObject>
#include <QTest>
#include <QThread>
#include <atomic>
#include <chrono>
#include <vector>
#include <zexium/live/qt/qt_scheduler.hpp>

using zexium::Clients::Scheduler;
using zexium::LiveQt::QtScheduler;

class TestQtScheduler : public QObject {
    Q_OBJECT

  private slots:
    void spawnRunsOffTheMainThread() {
        std::atomic<QThread *> ranOn{nullptr};
        QtScheduler owner;
        owner.scheduler().spawn([&ranOn] { ranOn = QThread::currentThread(); });
        QTRY_VERIFY(ranOn.load() != nullptr);
        QVERIFY(ranOn.load() != QThread::currentThread());
    }

    void postDeliversOnTheMainThreadInOrder() {
        std::vector<int> order;
        bool onMainThread = true;
        QtScheduler owner;
        const Scheduler scheduler = owner.scheduler();
        scheduler.spawn([&] {
            for (int index = 0; index < 3; ++index)
                scheduler.post([&order, &onMainThread, index] {
                    onMainThread = onMainThread && QThread::currentThread() == QCoreApplication::instance()->thread();
                    order.push_back(index);
                });
        });
        QTRY_COMPARE(order.size(), std::size_t{3});
        QCOMPARE(order, (std::vector<int>{0, 1, 2}));
        QVERIFY(onMainThread);
    }

    void postAfterRunsAfterTheDelay() {
        bool fired = false;
        QtScheduler owner;
        owner.scheduler().postAfter(std::chrono::milliseconds{20}, [&fired] { fired = true; });
        QVERIFY(!fired);
        QTRY_VERIFY(fired);
    }
};

QTEST_MAIN(TestQtScheduler)
#include "test_qt_scheduler.moc"
