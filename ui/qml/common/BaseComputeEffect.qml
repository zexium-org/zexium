import QtQuick
import zexium

BaseEffect {
    id: root

    property alias computeShader: compEffect.computeShader
    property alias autoWorkGroup: compEffect.autoWorkGroup
    property alias workGroupSizeX: compEffect.workGroupSizeX
    property alias workGroupSizeY: compEffect.workGroupSizeY
    property alias computeError: compEffect.error
    property var uniformMapping: ({
    })

    function buildUniforms() {
        var result = {
        };
        var _ = root._rev;
        if (!root.params)
            return result;

        var keys = Object.keys(root.params);
        for (var i = 0; i < keys.length; i++) {
            var key = keys[i];
            var val = root.evalParam(key, root.params[key]);
            if (typeof val === "boolean")
                val = val ? 1 : 0;

            var uniformName = root.uniformMapping[key] || key;
            result[uniformName] = val;
        }
        return result;
    }

    ComputeEffect {
        id: compEffect

        anchors.fill: parent
        source: root.sourceProxy
        params: root.buildUniforms()
        autoWorkGroup: true
    }

}
