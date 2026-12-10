#pragma once
#include <QList>
#include <QSet>
#include <QString>
#include <QVariant>
#include <bitset>
#include <zexium/ui/legacy/effect_model.hpp>

namespace zexium::UI {

using ClipID = int;

struct Keyframe {
    int frame;
    float value;
    int interpolationType;
};

struct AudioPluginState {
    QString id;
    bool enabled = true;
    QVariantMap params;
};

struct ClipData {
    int id;
    int sceneId = 0;
    QString type;
    int startFrame;
    int durationFrames;
    int layer;
    bool clipByUpperObject = false;

    mutable bool isSceneObject = false;
    mutable bool isSceneIdCached = false;

    QList<EffectModel *> effects;
    QList<AudioPluginState> audioPlugins;
    QVariantMap params;
};

struct SceneData {
    int id;
    QString name;
    QList<ClipData> clips;

    QSet<int> lockedLayers;
    QSet<int> hiddenLayers;

    int width = 1920;
    int height = 1080;
    double fps = 60.0;
    int totalFrames = 300;

    int startFrame = 0;
    int durationFrames = 0;

    QString gridMode = QStringLiteral("Auto");
    double gridBpm = 120.0;
    double gridOffset = 0.0;
    int gridInterval = 10;
    int gridSubdivision = 4;
    bool enableSnap = true;
    int magneticSnapRange = 10;
};
} // namespace zexium::UI
