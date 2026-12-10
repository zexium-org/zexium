#include <QSignalSpy>
#include <QTest>
#include <zexium/ui/transport_service.hpp>

using namespace zexium::UI;

class TestTransportService : public QObject {
    Q_OBJECT

  private slots:
    void initialState() {
        TransportService svc;
        QCOMPARE(svc.currentFrame(), 0);
        QCOMPARE(svc.isPlaying(), false);
        QCOMPARE(svc.playbackSpeed(), 1.0);
        QCOMPARE(svc.fps(), 60.0);
        QCOMPARE(svc.totalFrames(), 0);
    }

    void setCurrentFrame() {
        TransportService svc;
        QSignalSpy spy(&svc, &TransportService::currentFrameChanged);
        svc.setCurrentFrame(42);
        QCOMPARE(svc.currentFrame(), 42);
        QCOMPARE(spy.count(), 1);
    }

    void setCurrentFrameNoChange() {
        TransportService svc;
        svc.setCurrentFrame(5);
        QSignalSpy spy(&svc, &TransportService::currentFrameChanged);
        svc.setCurrentFrame(5);
        QCOMPARE(spy.count(), 0);
    }

    void togglePlay() {
        TransportService svc;
        QSignalSpy spy(&svc, &TransportService::isPlayingChanged);
        QVERIFY(!svc.isPlaying());

        svc.togglePlay();
        QVERIFY(svc.isPlaying());
        QCOMPARE(spy.count(), 1);

        svc.togglePlay();
        QVERIFY(!svc.isPlaying());
        QCOMPARE(spy.count(), 2);
    }

    void playPause() {
        TransportService svc;
        QVERIFY(!svc.isPlaying());
        svc.play();
        QVERIFY(svc.isPlaying());
        svc.pause();
        QVERIFY(!svc.isPlaying());
        QSignalSpy spy(&svc, &TransportService::isPlayingChanged);
        svc.play();
        QVERIFY(svc.isPlaying());
        QCOMPARE(spy.count(), 1);
        svc.play();
        QCOMPARE(spy.count(), 1);
    }

    void seekResetsOrigin() {
        TransportService svc;
        svc.setCurrentFrame_seek(100);
        QCOMPARE(svc.currentFrame(), 100);
    }

    void scrub() {
        TransportService svc;
        QVERIFY(!svc.isPlaying());
        svc.play();
        QVERIFY(svc.isPlaying());

        svc.beginScrub();
        QVERIFY(!svc.isPlaying());

        svc.scrubTo(50);
        QCOMPARE(svc.currentFrame(), 50);

        svc.scrubTo(50);
        QCOMPARE(svc.currentFrame(), 50);

        svc.endScrub();
        QTRY_COMPARE(svc.isPlaying(), true);
    }

    void scrubWhenNotPlaying() {
        TransportService svc;
        QVERIFY(!svc.isPlaying());
        svc.beginScrub();
        QVERIFY(!svc.isPlaying());
        svc.scrubTo(10);
        QCOMPARE(svc.currentFrame(), 10);
        svc.endScrub();
        QVERIFY(!svc.isPlaying());
    }

    void setPlaybackSpeed() {
        TransportService svc;
        QSignalSpy spy(&svc, &TransportService::playbackSpeedChanged);
        svc.setPlaybackSpeed(2.0);
        QCOMPARE(svc.playbackSpeed(), 2.0);
        QCOMPARE(spy.count(), 1);

        svc.togglePlay();
        QVERIFY(svc.isPlaying());
        QSignalSpy spyPlaying(&svc, &TransportService::playbackSpeedChanged);
        svc.setPlaybackSpeed(0.5);
        QCOMPARE(spyPlaying.count(), 0);
    }

    void setFps() {
        TransportService svc;
        QSignalSpy spy(&svc, &TransportService::fpsChanged);
        svc.setFps(30.0);
        QCOMPARE(svc.fps(), 30.0);
        QCOMPARE(spy.count(), 1);

        svc.setFps(30.0);
        QCOMPARE(spy.count(), 1);
    }

    void setTotalFrames() {
        TransportService svc;
        QSignalSpy spy(&svc, &TransportService::totalFramesChanged);
        svc.setTotalFrames(300);
        QCOMPARE(svc.totalFrames(), 300);
        QCOMPARE(spy.count(), 1);

        svc.setTotalFrames(300);
        QCOMPARE(spy.count(), 1);
    }
};

QTEST_MAIN(TestTransportService)
#include "test_transport_service.moc"
