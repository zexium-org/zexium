#include <QSignalSpy>
#include <QTest>
#include <bitset>
#include <zexium/engine/timeline/bake_controller.hpp>
#include <zexium/engine/timeline/ecs.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/ui/legacy/document_model.hpp>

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
        Scene scene;
        scene.id = SceneId{1};
        scene.name = "Test Scene";

        Clip c1;
        c1.id = ClipId{10};
        c1.layer = LayerIndex{2};
        c1.start = FrameIndex{0};
        c1.duration = FrameCount{100};
        c1.type = "video";
        QVERIFY(scene.clips.insert(c1));

        Clip c2;
        c2.id = ClipId{20};
        c2.layer = LayerIndex{3};
        c2.start = FrameIndex{50};
        c2.duration = FrameCount{150};
        c2.type = "audio";
        QVERIFY(scene.clips.insert(c2));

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

        Scene scene;
        scene.id = SceneId{2};

        Clip c;
        c.id = ClipId{5};
        c.start = FrameIndex{40};
        c.duration = FrameCount{30};
        c.type = "video";
        QVERIFY(scene.clips.insert(c));

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(2, 50);

        auto &state = ECS::instance().editState();
        QVERIFY(state.transforms.contains(5));
    }

    void onDemandExcludesOutOfRange() {
        SettingsManager::instance().setValue(QStringLiteral("bakeStrategy"), QStringLiteral("OnDemand"));
        SettingsManager::instance().setValue(QStringLiteral("onDemandPrefetchFrames"), 10);

        Scene scene;
        scene.id = SceneId{3};

        Clip c;
        c.id = ClipId{6};
        c.start = FrameIndex{0};
        c.duration = FrameCount{20};
        c.type = "video";
        QVERIFY(scene.clips.insert(c));

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(3, 50);

        auto &state = ECS::instance().editState();
        QVERIFY(!state.transforms.contains(6));
    }

    void clipIdOutOfRangeIgnored() {
        Scene scene;
        scene.id = SceneId{4};

        Clip c;
        c.id = ClipId{MAX_CLIP_ID + 10};
        c.start = FrameIndex{0};
        c.duration = FrameCount{100};
        c.type = "video";
        QVERIFY(scene.clips.insert(c));

        DocumentModel::instance().addScene(scene);

        BakeController::instance().bake(4, 0);

        auto &state = ECS::instance().editState();
        QVERIFY(!state.transforms.contains(MAX_CLIP_ID + 10));
    }

    void removesDeadClips() {
        Scene scene;
        scene.id = SceneId{5};

        Clip c1;
        c1.id = ClipId{30};
        c1.layer = LayerIndex{0};
        c1.start = FrameIndex{0};
        c1.duration = FrameCount{100};
        c1.type = "video";
        QVERIFY(scene.clips.insert(c1));

        DocumentModel::instance().addScene(scene);
        BakeController::instance().bake(5, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(state.transforms.contains(30));
        }

        DocumentModel::instance().removeClip(SceneId{5}, ClipId{30});
        BakeController::instance().bake(5, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(!state.transforms.contains(30));
        }
    }

    void triggerRebakeOnStructureChanged() {
        QObject::connect(&DocumentModel::instance(), SIGNAL(structureChanged()), &BakeController::instance(), SLOT(onStructureChanged()));

        Scene scene;
        scene.id = SceneId{6};

        Clip c;
        c.id = ClipId{40};
        c.layer = LayerIndex{0};
        c.start = FrameIndex{0};
        c.duration = FrameCount{100};
        c.type = "video";
        QVERIFY(scene.clips.insert(c));

        DocumentModel::instance().addScene(scene);
        BakeController::instance().bake(6, 0);

        {
            auto &state = ECS::instance().editState();
            QVERIFY(state.transforms.contains(40));
        }

        QSignalSpy spy(&DocumentModel::instance(), &DocumentModel::structureChanged);

        Clip c2;
        c2.id = ClipId{41};
        c2.layer = LayerIndex{1};
        c2.start = FrameIndex{10};
        c2.duration = FrameCount{50};
        c2.type = "video";
        DocumentModel::instance().addClip(SceneId{6}, c2);

        auto &state = ECS::instance().editState();
        QVERIFY(state.transforms.contains(40));
        QVERIFY(state.transforms.contains(41));
    }

    void relTimeComputation() {
        Scene scene;
        scene.id = SceneId{7};

        Clip c;
        c.id = ClipId{50};
        c.layer = LayerIndex{0};
        c.start = FrameIndex{20};
        c.duration = FrameCount{100};
        c.type = "video";
        QVERIFY(scene.clips.insert(c));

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
