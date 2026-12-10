#include <QSignalSpy>
#include <QTest>
#include <zexium/ui/legacy/document_model.hpp>

using namespace zexium::Core;

namespace {
auto makeScene(int id, const char *name = "scene") -> Scene {
    Scene scene;
    scene.id = SceneId{id};
    scene.name = name;
    return scene;
}

auto makeClip(int id, int start, int duration) -> Clip {
    Clip clip;
    clip.id = ClipId{id};
    clip.start = FrameIndex{start};
    clip.duration = FrameCount{duration};
    return clip;
}
} // namespace

class TestDocumentModel : public QObject {
    Q_OBJECT

  private slots:
    void init() { DocumentModel::instance().clear(); }

    void singletonReturnsSameInstance() { QCOMPARE(&DocumentModel::instance(), &DocumentModel::instance()); }

    void projectSettingsRoundTrip() {
        ProjectSettings expected;
        expected.name = "project";
        expected.defaultSceneWidth = 1280;
        expected.defaultFps = 30.0;
        expected.highBitDepth = true;
        DocumentModel::instance().setProjectSettings(expected);
        QVERIFY(DocumentModel::instance().projectSettings() == expected);
    }

    void addSceneIsFindableAndNotifies() {
        auto &model = DocumentModel::instance();
        QSignalSpy spy(&model, &DocumentModel::structureChanged);
        QVERIFY(model.addScene(makeScene(42, "found")));
        QCOMPARE(spy.count(), 1);
        const Scene *found = model.findScene(SceneId{42});
        QVERIFY(found != nullptr);
        QCOMPARE(found->name, std::string("found"));
        QVERIFY(model.findScene(SceneId{43}) == nullptr);
    }

    void addSceneRejectsDuplicateId() {
        auto &model = DocumentModel::instance();
        QVERIFY(model.addScene(makeScene(1, "first")));
        QSignalSpy spy(&model, &DocumentModel::structureChanged);
        QVERIFY(!model.addScene(makeScene(1, "second")));
        QCOMPARE(spy.count(), 0);
        QCOMPARE(model.scenes().size(), std::size_t{1});
        QCOMPARE(model.findScene(SceneId{1})->name, std::string("first"));
    }

    void removeSceneNotifiesOnlyWhenRemoved() {
        auto &model = DocumentModel::instance();
        QVERIFY(model.addScene(makeScene(1)));
        QSignalSpy spy(&model, &DocumentModel::structureChanged);
        QVERIFY(!model.removeScene(SceneId{99}));
        QCOMPARE(spy.count(), 0);
        QVERIFY(model.removeScene(SceneId{1}));
        QCOMPARE(spy.count(), 1);
        QVERIFY(model.scenes().empty());
    }

    void updateSceneSettingsKeepsClips() {
        auto &model = DocumentModel::instance();
        Scene scene = makeScene(1, "old");
        QVERIFY(scene.clips.insert(makeClip(7, 0, 10)));
        QVERIFY(model.addScene(std::move(scene)));

        Scene settings = makeScene(1, "new");
        settings.width = 640;
        QVERIFY(model.updateSceneSettings(std::move(settings)));

        const Scene *updated = model.findScene(SceneId{1});
        QVERIFY(updated != nullptr);
        QCOMPARE(updated->name, std::string("new"));
        QCOMPARE(updated->width, 640);
        QVERIFY(updated->clips.contains(ClipId{7}));
        QVERIFY(!model.updateSceneSettings(makeScene(99)));
    }

    void setClipsReplacesClips() {
        auto &model = DocumentModel::instance();
        QVERIFY(model.addScene(makeScene(1)));
        IdentifiedVector<ClipId, Clip> clips;
        QVERIFY(clips.insert(makeClip(1, 0, 5)));
        QVERIFY(clips.insert(makeClip(2, 5, 5)));
        QVERIFY(model.setClips(SceneId{1}, std::move(clips)));
        QCOMPARE(model.findScene(SceneId{1})->clips.size(), std::size_t{2});
        QVERIFY(!model.setClips(SceneId{99}, {}));
    }

    void addAndRemoveClip() {
        auto &model = DocumentModel::instance();
        QVERIFY(model.addScene(makeScene(1)));
        QSignalSpy spy(&model, &DocumentModel::structureChanged);

        QVERIFY(model.addClip(SceneId{1}, makeClip(5, 0, 30)));
        QCOMPARE(spy.count(), 1);
        const Clip *clip = model.findClip(SceneId{1}, ClipId{5});
        QVERIFY(clip != nullptr);
        QCOMPARE(clip->end(), FrameIndex{30});

        QVERIFY(!model.addClip(SceneId{1}, makeClip(5, 0, 1)));
        QVERIFY(!model.addClip(SceneId{99}, makeClip(6, 0, 1)));
        QCOMPARE(spy.count(), 1);

        QVERIFY(model.removeClip(SceneId{1}, ClipId{5}));
        QVERIFY(!model.removeClip(SceneId{1}, ClipId{5}));
        QCOMPARE(spy.count(), 2);
        QVERIFY(model.findClip(SceneId{1}, ClipId{5}) == nullptr);
    }

    void clearRemovesScenesAndNotifies() {
        auto &model = DocumentModel::instance();
        QVERIFY(model.addScene(makeScene(1)));
        QSignalSpy spy(&model, &DocumentModel::structureChanged);
        model.clear();
        QCOMPARE(spy.count(), 1);
        QVERIFY(model.scenes().empty());
    }
};

QTEST_MAIN(TestDocumentModel)
#include "test_document_model.moc"
