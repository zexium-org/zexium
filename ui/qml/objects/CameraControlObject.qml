import QtQuick
import QtQuick3D
import "qrc:/qt/qml/zexium/ui/qml/common" as Common

Node {
    id: root

    property bool isCameraControl: true
    property Item renderHost: null
    property int clipId: -1
    property int sceneId: -1
    property int clipStartFrame: 0
    property int clipDurationFrames: 0
    property int clipLayer: -1
    property int currentFrame: 0
    property var rawEffectModels: []
    property int _tmRev: 0
    property alias revision: root._tmRev
    property Item fbCaptureItem: _dummyCapture
    property bool _registered: false
    readonly property int relFrame: currentFrame - clipStartFrame
    readonly property real projectFps: (Workspace.currentTimeline && Workspace.currentTimeline.project) ? Workspace.currentTimeline.project.fps : 60
    property int layerCount: Math.max(1, Number(evalCameraParam("layerCount", 1)))
    property real camX: Number(evalCameraParam("x", 0))
    property real camY: Number(evalCameraParam("y", 0))
    property real camZ: Number(evalCameraParam("z", 0))
    property real tarX: Number(evalCameraParam("tx", 0))
    property real tarY: Number(evalCameraParam("ty", 0))
    property real tarZ: Number(evalCameraParam("tz", 0))
    property real roll: Number(evalCameraParam("roll", 0))
    property real fov: Math.max(1, Math.min(170, Number(evalCameraParam("fov", 30))))
    property alias camera: cam
    readonly property real _defaultDist: {
        var h = (Workspace.currentTimeline && Workspace.currentTimeline.project) ? Workspace.currentTimeline.project.height : 1080;
        return h / (2 * Math.tan(fov * Math.PI / 360));
    }

    function evalCameraParam(paramName, fallback) {
        var v = evalParam("camera_control", paramName, undefined);
        if (v !== undefined && v !== null)
            return v;

        return evalParam("camera", paramName, fallback);
    }

    function evalParam(effectId, paramName, fallback) {
        var _ = root._tmRev;
        if (root.rawEffectModels) {
            for (var i = 0; i < root.rawEffectModels.length; i++) {
                var eff = root.rawEffectModels[i];
                if (eff.id === effectId) {
                    if (eff.evaluatedParam) {
                        var v = eff.evaluatedParam(paramName, root.relFrame, root.projectFps);
                        if (v !== undefined && v !== null)
                            return v;

                    }
                    if (eff.params && eff.params[paramName] !== undefined)
                        return eff.params[paramName];

                }
            }
        }
        return fallback;
    }

    function _tryRegister() {
        if (_registered)
            return ;

        if (renderHost && renderHost.parent && typeof renderHost.parent.registerCameraControl === "function") {
            renderHost.parent.registerCameraControl(root);
            _registered = true;
        }
    }

    function _tryUnregister() {
        if (!_registered)
            return ;

        if (renderHost && renderHost.parent && typeof renderHost.parent.unregisterCameraControl === "function")
            renderHost.parent.unregisterCameraControl(root);

        _registered = false;
    }

    Component.onCompleted: {
        Qt.callLater(_tryRegister);
    }
    Component.onDestruction: {
        _tryUnregister();
    }
    onRenderHostChanged: {
        _tryUnregister();
        Qt.callLater(_tryRegister);
    }

    Instantiator {
        model: root.rawEffectModels

        Connections {
            function onParamsChanged() {
                root._tmRev++;
            }

            function onKeyframeTracksChanged() {
                root._tmRev++;
            }

            target: modelData
            ignoreUnknownSignals: true
        }

    }

    PerspectiveCamera {
        id: cam

        readonly property vector3d _target: Qt.vector3d(root.tarX, -root.tarY, root.tarZ)
        readonly property vector3d _dir: {
            var d = position.minus(_target);
            var len = Math.sqrt(d.x * d.x + d.y * d.y + d.z * d.z);
            return len > 0 ? Qt.vector3d(d.x / len, d.y / len, d.z / len) : Qt.vector3d(0, 0, 1);
        }

        fieldOfView: root.fov
        clipFar: 5000
        position: Qt.vector3d(root.camX, -root.camY, root._defaultDist + root.camZ)
        eulerRotation: {
            var d = _dir;
            var pitch = Math.asin(-d.y) * 180 / Math.PI;
            var yaw = Math.atan2(d.x, d.z) * 180 / Math.PI;
            return Qt.vector3d(pitch, yaw, root.roll);
        }
    }

    Item {
        id: _dummyCapture

        width: 1
        height: 1
        visible: false
    }

}
