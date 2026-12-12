#include <algorithm>
#include <array>
#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include <zexium/features/settings/defaults.hpp>

namespace zexium::Features::Settings {

namespace {

using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingValue;

/// プラグイン形式ごとの探索元。keys: "pluginEnable<format>"、"pluginPaths<format>"。
struct PluginSource {
    std::string_view format;
    std::string_view directory;
    std::string_view variable;
    std::vector<std::string_view> systemDirectories;
};

[[nodiscard]] auto pluginSources() -> std::vector<PluginSource> {
    return {
        {"LADSPA", "ladspa", "LADSPA_PATH", {"/usr/lib/ladspa", "/usr/local/lib/ladspa"}},
        {"DSSI", "dssi", "DSSI_PATH", {"/usr/lib/dssi", "/usr/local/lib/dssi"}},
        {"LV2", "lv2", "LV2_PATH", {"/usr/lib/lv2", "/usr/local/lib/lv2"}},
        {"VST2", "vst2", "VST_PATH", {"/usr/lib/vst", "/usr/lib/vst2", "/usr/local/lib/vst", "/usr/local/lib/vst2"}},
        {"VST3", "vst3", "VST3_PATH", {"/usr/lib/vst3", "/usr/local/lib/vst3"}},
        {"CLAP", "clap", "CLAP_PATH", {"/usr/lib/clap", "/usr/local/lib/clap"}},
        {"SF2", "sf2", "SF2_PATH", {"/usr/share/soundfonts", "/usr/share/sounds/sf2"}},
        {"SFZ", "sfz", "SFZ_PATH", {"/usr/share/sounds/sfz"}},
        {"JSFX", "jsfx", "", {}},
        {"Effects", "effects", "zexium_EFFECTS_PATH", {}},
        {"Objects", "objects", "zexium_OBJECTS_PATH", {}},
    };
}

[[nodiscard]] auto splitList(const std::string &list, char separator) -> std::vector<std::string> {
    std::vector<std::string> parts;
    std::string::size_type begin = 0;
    while (begin <= list.size()) {
        const auto end = std::min(list.find(separator, begin), list.size());
        if (end > begin)
            parts.push_back(list.substr(begin, end - begin));
        begin = end + 1;
    }
    return parts;
}

/// 探索パスの既定: 環境変数の列、<home>/.<directory>、相対名 <directory>、システム標準。重複は先頭を残す。
[[nodiscard]] auto pluginPaths(const PluginSource &source, const Clients::EnvironmentClient &environment) -> SettingArray {
    std::vector<std::string> paths;
    if (!source.variable.empty())
        if (const auto value = environment.variable(source.variable))
            paths = splitList(*value, environment.listSeparator);
    paths.push_back(environment.homeDirectory() + "/." + std::string{source.directory});
    paths.emplace_back(source.directory);
    for (const std::string_view system : source.systemDirectories)
        paths.emplace_back(system);

    SettingArray unique;
    for (std::string &path : paths)
        if (std::ranges::none_of(unique, [&path](const SettingValue &seen) { return *seen.get<std::string>() == path; }))
            unique.emplace_back(std::move(path));
    return unique;
}

[[nodiscard]] auto defaultShortcuts() -> SettingObject {
    constexpr auto table = std::to_array<std::pair<std::string_view, std::string_view>>({
        {"project.new", "Ctrl+N"},
        {"project.save", "Ctrl+S"},
        {"project.open", "Ctrl+O"},
        {"project.saveAs", "Ctrl+Shift+S"},
        {"project.export", "Ctrl+E"},
        {"app.quit", "Ctrl+Q"},
        {"app.settings", "Ctrl+P"},
        {"edit.undo", "Ctrl+Z"},
        {"edit.redo", "Ctrl+Shift+Z"},
        {"edit.cut", "Ctrl+X"},
        {"edit.copy", "Ctrl+C"},
        {"edit.paste", "Ctrl+V"},
        {"edit.delete", "Delete"},
        {"edit.duplicate", "Ctrl+D"},
        {"transport.playPause", "Space"},
        {"transport.nextFrame", "Right"},
        {"transport.prevFrame", "Left"},
        {"transport.jumpStart", "Home"},
        {"transport.jumpEnd", "End"},
        {"view.zoomIn", "Ctrl++"},
        {"view.zoomOut", "Ctrl+-"},
        {"view.timeline", "F3"},
        {"view.objectSettings", "F4"},
        {"project.settings", "Alt+Enter"},
        {"timeline.split", "S"},
        {"timeline.moveUp", "Alt+Up"},
        {"timeline.moveDown", "Alt+Down"},
        {"timeline.nudgeLeft", "Alt+Left"},
        {"timeline.nudgeRight", "Alt+Right"},
        {"timeline.addScene", "Ctrl+T"},
        {"timeline.sceneSettings", "Alt+S"},
        {"timeline.removeScene", "Ctrl+Shift+Delete"},
        {"timeline.layerLock", "Ctrl+L"},
        {"timeline.layerHide", "Ctrl+H"},
    });
    SettingObject shortcuts;
    for (const auto &[action, accelerator] : table)
        Clients::set(shortcuts, std::string{action}, SettingValue{std::string{accelerator}});
    return shortcuts;
}

void addIntegers(SettingObject &settings) {
    constexpr auto table = std::to_array<std::pair<std::string_view, std::int64_t>>({
        {"maxImageSize", 8192},
        {"cacheSize", 512},
        {"undoCount", 32},
        {"renderThreads", 0},
        {"backupInterval", 5},
        {"defaultProjectWidth", 1920},
        {"defaultProjectHeight", 1080},
        {"defaultProjectFrames", 3600},
        {"defaultProjectSampleRate", 48000},
        {"defaultClipDuration", 100},
        {"timelineTrackHeight", 30},
        {"timelineHeaderHeight", 28},
        {"timelineRulerHeight", 32},
        {"timelineMaxLayers", 128},
        {"timelineLayerHeaderWidth", 60},
        {"timelineRulerTimeWidth", 70},
        {"timelineClipResizeHandleWidth", 10},
        {"splashDuration", 1000},
        {"splashSize", 512},
        {"appStartupDelay", 1000},
        {"exportImageQuality", 95},
        {"exportSequencePadding", 6},
        {"minClipDurationFrames", 5},
        {"magneticSnapRange", 10},
        {"timelineZoomMin", 10},
        {"timelineZoomMax", 400},
        {"timelineZoomStep", 10},
        {"videoDecoderIndexReserve", 108000},
        {"videoDecoderMinCacheMB", 64},
        {"hwFramePoolSize", 32},
        {"exportDefaultBitrateMbps", 15},
        {"exportDefaultCrf", 20},
        {"exportDefaultAudioBitrateKbps", 192},
        {"exportFrameSettleMs", 33},
        {"exportProgressInterval", 5},
        {"audioChannels", 2},
        {"audioPluginMaxBlockSize", 4096},
        {"sceneWidthMax", 8000},
        {"sceneHeightMax", 8000},
        {"sceneFramesMin", 100},
        {"sceneFramesMax", 24000},
        {"sceneFramesStep", 100},
        {"recentProjectMaxCount", 10},
        {"luaHookIntervalMs", 16},
    });
    for (const auto &[key, value] : table)
        Clients::set(settings, std::string{key}, SettingValue{value});
}

void addFlagsAndText(SettingObject &settings) {
    constexpr auto flags = std::to_array<std::pair<std::string_view, bool>>({
        {"showConfirmOnClose", true},
        {"enableAutoBackup", true},
        {"enableSnap", true},
        {"splitAtCursor", true},
        {"showLayerRange", true},
    });
    for (const auto &[key, value] : flags)
        Clients::set(settings, std::string{key}, SettingValue{value});

    constexpr auto texts = std::to_array<std::pair<std::string_view, std::string_view>>({
        {"theme", "Dark"},
        {"timeUnit", "frame"},
        {"exportDefaultCodec", "h264_vaapi"},
        {"exportDefaultAudioCodec", "aac"},
    });
    for (const auto &[key, value] : texts)
        Clients::set(settings, std::string{key}, SettingValue{std::string{value}});

    Clients::set(settings, "defaultProjectFps", SettingValue{60.0});
    Clients::set(settings, "textPaddingMultiplier", SettingValue{4.0});
    Clients::set(settings, "packageRepositoryUrls", SettingValue{SettingArray{SettingValue{std::string{"https://codeberg.org/taisho-guy/zexium/raw/branch/main/repos/zexium.json"}}}});
}

/// loaded の "shortcuts" を既定の shortcuts へキー単位で合成する。どちらかがオブジェクトでなければ置換する。
void mergeShortcuts(SettingObject &values, SettingValue loaded) {
    const SettingValue *current = Clients::find(values, "shortcuts");
    const auto *currentObject = current == nullptr ? nullptr : current->get<SettingObject>();
    const auto *loadedObject = loaded.get<SettingObject>();
    if (currentObject == nullptr || loadedObject == nullptr) {
        Clients::set(values, "shortcuts", std::move(loaded));
        return;
    }
    SettingObject merged = *currentObject;
    for (const auto &[action, accelerator] : *loadedObject)
        Clients::set(merged, action, accelerator);
    Clients::set(values, "shortcuts", SettingValue{std::move(merged)});
}

} // namespace

auto defaultSettings(const Clients::EnvironmentClient &environment) -> SettingObject {
    SettingObject settings;
    for (const PluginSource &source : pluginSources()) {
        Clients::set(settings, "pluginEnable" + std::string{source.format}, SettingValue{true});
        Clients::set(settings, "pluginPaths" + std::string{source.format}, SettingValue{pluginPaths(source, environment)});
    }
    addIntegers(settings);
    addFlagsAndText(settings);
    Clients::set(settings, "shortcuts", SettingValue{defaultShortcuts()});
    return settings;
}

auto initialState(const Clients::EnvironmentClient &environment, Clients::SettingsStorageClient::Result loaded) -> State {
    State state{.values = defaultSettings(environment)};
    if (!loaded) {
        state.failure = std::move(loaded).error();
        return state;
    }
    for (auto &[key, value] : *loaded) {
        if (key == "shortcuts")
            mergeShortcuts(state.values, std::move(value));
        else
            Clients::set(state.values, std::move(key), std::move(value));
    }
    return state;
}

} // namespace zexium::Features::Settings
