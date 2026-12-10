# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# effects / objects は実行時ロードのため含めない。

set(ZEXIUM_QML_FILES
    ui/qml/AboutWindow.qml
    ui/qml/CompositeView.qml
    ui/qml/ExportDialog.qml
    ui/qml/MainWindow.qml
    ui/qml/PackageManagerWindow.qml
    ui/qml/ProjectLauncherWindow.qml
    ui/qml/ProjectSettingsWindow.qml
    ui/qml/SceneRenderer.qml
    ui/qml/SceneSettingsWindow.qml
    ui/qml/SettingDialog.qml
    ui/qml/SystemSettingsWindow.qml
    ui/qml/TimelineWindow.qml
    ui/qml/common/AudioPluginMenu.qml
    ui/qml/common/AviQtlIcon.qml
    ui/qml/common/AviQtlWindow.qml
    ui/qml/common/BaseComputeEffect.qml
    ui/qml/common/BaseEffect.qml
    ui/qml/common/BaseObject.qml
    ui/qml/common/ControlLoader.qml
    ui/qml/common/EasingConfigWindow.qml
    ui/qml/common/IconMenuItem.qml
    ui/qml/common/Icons.js            # 生成物: tools/icons.lua（just build が configure 前に生成）
    ui/qml/common/Logger.js
    ui/qml/common/NodeLoader.qml
    ui/qml/common/ObjectRenderer.qml
    ui/qml/common/ParamControl.qml
    ui/qml/common/ZexiumIcon.qml
    ui/qml/common/ZexiumWindow.qml
    ui/qml/settings/AppearanceSettingsPage.qml
    ui/qml/settings/DecodeAudioSettingsPage.qml
    ui/qml/settings/ExportSettingsPage.qml
    ui/qml/settings/GeneralSettingsPage.qml
    ui/qml/settings/PerformanceSettingsPage.qml
    ui/qml/settings/PluginSettingsPage.qml
    ui/qml/settings/ProjectSettingsPage.qml
    ui/qml/settings/ShortcutSettingsPage.qml
    ui/qml/settings/TimelineSettingsPage.qml
    ui/qml/timeline/ClipItem.qml
    ui/qml/timeline/LayerHeader.qml
    ui/qml/timeline/Ruler.qml
    ui/qml/timeline/TimelineGrid.qml
    ui/qml/timeline/TimelineView.qml
)
