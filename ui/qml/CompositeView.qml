import zexium
import QtQuick

Item {
    id: root

    property var layerStates: ({
    })
    property var clipModel: []
    property int projectWidth: (Workspace.currentTimeline && Workspace.currentTimeline.project) ? Workspace.currentTimeline.project.width : 1920
    property int projectHeight: (Workspace.currentTimeline && Workspace.currentTimeline.project) ? Workspace.currentTimeline.project.height : 1080
    property int currentFrame: (Workspace.currentTimeline && Workspace.currentTimeline.transport) ? Workspace.currentTimeline.transport.currentFrame : 0
    property int sceneId: -1
    property var sceneStack: sceneId >= 0 ? [sceneId] : []
    property bool exportMode: false
    property alias renderItem: renderer

    CompositeRendererItem {
        id: renderer

        readonly property double aspect: root.projectWidth / root.projectHeight

        anchors.centerIn: parent
        width: root.exportMode ? root.projectWidth : Math.min(parent.width, parent.height * aspect)
        height: root.exportMode ? root.projectHeight : Math.min(parent.height, parent.width / aspect)
        focus: true
        clipModel: root.clipModel
        layerStates: root.layerStates ?? ({
        })
        sceneId: root.sceneId
        projectWidth: root.projectWidth
        projectHeight: root.projectHeight
        currentFrame: root.currentFrame
        frameStore: typeof videoFrameStore !== "undefined" ? videoFrameStore : null
        fps: (Workspace.currentTimeline && Workspace.currentTimeline.project) ? Workspace.currentTimeline.project.fps : 60
        Keys.onSpacePressed: {
            if (Workspace.currentTimeline && Workspace.currentTimeline.transport)
                Workspace.currentTimeline.transport.togglePlay();

        }
    }

}
