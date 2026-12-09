import QtQuick
import "qrc:/qt/qml/zexium/ui/qml/common" as Common

Common.BaseEffect {
    id: root

    property real range: Math.max(0, root.evalNumber("strength", 0.1) * 2000)
    property real centerX: root.evalNumber("x", 0)
    property real centerY: root.evalNumber("y", 0)
    property bool fixedSize: root.evalParam("fixedSize", false)
    property real samples: root.evalNumber("samples", 10)
    readonly property real strength: range

    ShaderEffect {
        id: blurPass

        property variant source: root.sourceProxy
        property real samples: root.samples
        property real strength: root.strength
        property real centerX: root.centerX
        property real centerY: root.centerY
        property real fixedSize: 0
        property real targetWidth: root.width
        property real targetHeight: root.height

        anchors.fill: parent
        visible: !root.fixedSize
        fragmentShader: "radialblur.frag.qsb"
    }

    ShaderEffectSource {
        id: blurProxy

        sourceItem: blurPass
        hideSource: false
        visible: false
        live: true
    }

    ShaderEffect {
        property variant source: blurProxy
        property variant maskSource: root.sourceProxy

        anchors.fill: parent
        visible: root.fixedSize
        fragmentShader: "mask.frag.qsb"
    }

}
