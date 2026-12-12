#pragma once
#include <QDir>
#include <QString>
#include <lua.hpp>

namespace zexium::UI {

struct HostApiTable {
    void (*log)(const char *msg);

    void (*transport_play)();
    void (*transport_pause)();
    void (*transport_toggle)();
    void (*transport_seek)(int frame);
    int (*transport_get_frame)();
    int (*transport_is_playing)();

    void (*clip_create)(const char *type, int startFrame, int layer);
    void (*clip_delete)(int clipId);
    void (*clip_update)(int clipId, int layer, int startFrame, int duration);
    void (*clip_select)(int clipId);

    int (*project_get_width)();
    int (*project_get_height)();
    double (*project_get_fps)();

    void (*scene_create)(const char *name);
    void (*scene_switch)(int sceneId);

    void (*command_begin_group)(const char *text);
    void (*command_end_group)();
};

/// 旧 Mod 実行系。Lua の host API は TimelineController に束縛されるため ui に置く（V3 の解消）。
/// 起動とフック呼び出しは ModsFeature が ScriptClient 経由で駆動する。host API を Action 経由へ移すのは P8（TimelineFeature）。
class ModEngine {
  public:
    static ModEngine &instance();

    void initialize(void *ecsPtr);
    void registerController(void *controller);
    void loadPlugins();
    void onUpdate();

    lua_State *state() { return L; }

  private:
    ModEngine() = default;
    ~ModEngine();
    ModEngine(const ModEngine &) = delete;
    ModEngine &operator=(const ModEngine &) = delete;
    lua_State *L = nullptr;
    void _registerZexiumAPI();
};

} // namespace zexium::UI
