#include <QSignalSpy>
#include <QTest>
#include <bitset>
#include <zexium/core/document_model.hpp>
#include <zexium/core/settings_manager.hpp>
#include <zexium/engine/timeline/bake_controller.hpp>
#include <zexium/engine/timeline/ecs.hpp>

using namespace zexium::Core;
using namespace zexium::Engine::Timeline;

class TestBakeController : public QObject {
    Q_OBJECT

  private slots:
    void init() {
        DocumentModel::instance().clear();

        QObject::disconnect(&DocumentModel::instance(), nullptr, &BakeController::instance(), nullptr);

        std::bitset<MAX_CLIP_ID> empty;
        ECS::instance().syncClipIds(empty);
        ECS::instance().commit();
    }

    void cleanup() {
        SettingsManager::instance().setValue(QStringLiteral("bakeStrategy"), QStringLiteral("FullBake"));
        SettingsManager::instance().setValue(QStringLiteral("onDemandPrefetchFrames"), 30);
    }

    void fullBakeAllClips() {
        SceneSettings scene;
        scene.id = 1;
        scene.name = QStringLiteral("Test Scene");

        Clip c1;
        c1.id = 10;
        c1.layer = 2;
        c1.startFrame = 0;
        c1.durationFrames = 100;
        c1.type = QStringLiteral("video");
        scene.clips.push_back(c1);

        Clip c2;
        c2.id = 20;
        c2.layer = 3;
        c2.startFrame = 50;
        c2.durationFrames = 150;
        c2.type = QStringLiteral("audio");
        scene.clips.push_back(c2);

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(1, 60);

        auto &state = ECS::instance().editState();
        QVERIFY(state.transforms.contains(10));
        QVERIFY(state.transforms.contains(20));
        QVERIFY(!state.transforms.contains(99));

        auto *t = state.transforms.find(10);
        QCOMPARE(t->layer, 2);
        QCOMPARE(t->startFrame, 0);
        QCOMPARE(t->durationFrames, 100);

        QVERIFY(state.audioStates.contains(20));
        auto *a = state.audioStates.find(20);
        QCOMPARE(a->clipId, 20);
        QVERIFY(!a->mute);
    }

    void onDemandIncludesInRange() {
        SettingsManager::instance().setValue(QStringLiteral("bakeStrategy"), QStringLiteral("OnDemand"));
        SettingsManager::instance().setValue(QStringLiteral("onDemandPrefetchFrames"), 10);

        SceneSettings scene;
        scene.id = 2;

        Clip c;
        c.id = 5;
        c.startFrame = 40;
        c.durationFrames = 30;
        c.type = QStringLiteral("video");
        scene.clips.push_back(c);

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(2, 50);

        auto &state = ECS::instance().editState();
        QVERIFY(state.transforms.contains(5));
    }

    void onDemandExcludesOutOfRange() {
        SettingsManager::instance().setValue(QStringLiteral("bakeStrategy"), QStringLiteral("OnDemand"));
        SettingsManager::instance().setValue(QStringLiteral("onDemandPrefetchFrames"), 10);

        SceneSettings scene;
        scene.id = 3;

        Clip c;
        c.id = 6;
        c.startFrame = 0;
        c.durationFrames = 20;
        c.type = QStringLiteral("video");
        scene.clips.push_back(c);

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(3, 50);

        auto &state = ECS::instance().editState();
        QVERIFY(!state.transforms.contains(6));
    }

    void clipIdOutOfRangeIgnored() {
        SceneSettings scene;
        scene.id = 4;

        Clip c;
        c.id = MAX_CLIP_ID + 10;
        c.startFrame = 0;
        c.durationFrames = 100;
        c.type = QStringLiteral("video");
        scene.clips.push_back(c);

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(4, 0);

        auto &state = ECS::instance().editState();
        QVERIFY(!state.transforms.contains(MAX_CLIP_ID + 10));
    }

    void removesDeadClips() {
        SceneSettings scene;
        scene.id = 5;

        Clip c1;
        c1.id = 30;
        c1.layer = 0;
        c1.startFrame = 0;
        c1.durationFrames = 100;
        c1.type = QStringLiteral("video");
        scene.clips.push_back(c1);

        DocumentModel::instance().addScene(scene);
        BakeController::instance().bake(5, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(state.transforms.contains(30));
        }

        DocumentModel::instance().removeClip(5, 30);
        BakeController::instance().bake(5, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(!state.transforms.contains(30));
        }
    }

    void triggerRebakeOnStructureChanged() {
        QObject::connect(&DocumentModel::instance(), SIGNAL(structureChanged()), &BakeController::instance(), SLOT(onStructureChanged()));

        SceneSettings scene;
        scene.id = 6;

        Clip c;
        c.id = 40;
        c.layer = 0;
        c.startFrame = 0;
        c.durationFrames = 100;
        c.type = QStringLiteral("video");
        scene.clips.push_back(c);

        DocumentModel::instance().addScene(scene);
        BakeController::instance().bake(6, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(state.transforms.contains(40));
        }

        QSignalSpy spy(&DocumentModel::instance(), &DocumentModel::structureChanged);

        Clip c2;
        c2.id = 41;
        c2.layer = 1;
        c2.startFrame = 10;
        c2.durationFrames = 50;
        c2.type = QStringLiteral("video");
        DocumentModel::instance().addClip(6, c2);

        auto &state = ECS::instance().editState();
        QVERIFY(state.transforms.contains(40));
        QVERIFY(state.transforms.contains(41));
    }

    void relTimeComputation() {
        SceneSettings scene;
        scene.id = 7;

        Clip c;
        c.id = 50;
        c.layer = 0;
        c.startFrame = 20;
        c.durationFrames = 100;
        c.type = QStringLiteral("video");
        scene.clips.push_back(c);

        DocumentModel::instance().addScene(scene);
        BakeController::instance().bake(7, 40);

        auto &state = ECS::instance().editState();
        auto *t = state.transforms.find(50);
        QVERIFY(t != nullptr);
        QCOMPARE(t->timePosition, 20.0);
    }
};

QTEST_MAIN(TestBakeController)
#include "test_bake_controller.moc"
