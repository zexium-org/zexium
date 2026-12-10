#include <zexium/script/lua_host.hpp>
#include <QDebug>
#include <cmath>
#include <iostream>
#include <lua.hpp>
#include <unordered_map>
#include <vector>

namespace zexium::Scripting {

auto LuaHost::instance() -> LuaHost & {
    static LuaHost inst;
    return inst;
}

LuaHost::LuaHost() : L(nullptr) { initialize(); }

LuaHost::~LuaHost() {
    if (L != nullptr) {
        lua_close(L);
        L = nullptr;
    }
}

static void setupLuaState(lua_State *L) {
    luaL_openlibs(L);

    lua_getglobal(L, "math");
    lua_setglobal(L, "m");

    const char *math_shortcuts = "sin = math.sin; cos = math.cos; tan = math.tan; "
                                 "abs = math.abs; max = math.max; min = math.min; "
                                 "floor = math.floor; ceil = math.ceil; pi = math.pi; "
                                 "random = math.random;";

    if (luaL_dostring(L, math_shortcuts) != LUA_OK) {
        qWarning() << "[LuaHost] スレッドローカルLuaステートの初期化に失敗:" << lua_tostring(L, -1);
        lua_pop(L, 1);
    }
}

void LuaHost::initialize() {
    if (L != nullptr) {
        lua_close(L);
    }
    L = luaL_newstate();
    setupLuaState(L);
    qDebug() << "[LuaHost] LuaJITエンジンを初期化しました (Main Thread)";
}

struct ThreadLocalLua {
    ThreadLocalLua(const ThreadLocalLua &) = delete;
    auto operator=(const ThreadLocalLua &) -> ThreadLocalLua & = delete;

    lua_State *state = nullptr;
    std::unordered_map<std::string, int> compiledRegistry;

    ThreadLocalLua() : state(luaL_newstate()) {

        if (state != nullptr) {
            setupLuaState(state);
        }
    }

    ~ThreadLocalLua() {
        if (state != nullptr) {
            for (auto const &[expr, ref] : compiledRegistry) {
                luaL_unref(state, LUA_REGISTRYINDEX, ref);
            }
        }
        if (state != nullptr) {
            lua_close(state);
            state = nullptr;
        }
    }
};

auto LuaHost::evaluate(const std::string &expression, double time, int index, double currentValue) -> double {
    thread_local ThreadLocalLua t_lua;
    lua_State *threadL = t_lua.state;

    if (threadL == nullptr) {
        return currentValue;
    }

    lua_settop(threadL, 0);

    lua_pushnumber(threadL, time);
    lua_setglobal(threadL, "time");

    lua_pushnumber(threadL, time);
    lua_setglobal(threadL, "t");

    lua_pushinteger(threadL, index);
    lua_setglobal(threadL, "index");

    lua_pushnumber(threadL, currentValue);
    lua_setglobal(threadL, "value");

    lua_pushnumber(threadL, currentValue);
    lua_setglobal(threadL, "v");

    int ref = LUA_REFNIL;
    auto it = t_lua.compiledRegistry.find(expression);
    if (it == t_lua.compiledRegistry.end()) {
        std::string code = "return " + expression;
        if (luaL_loadstring(threadL, code.c_str()) != LUA_OK) {
            qWarning() << "[LuaHost] パースエラー:" << QString::fromStdString(expression) << "->" << lua_tostring(threadL, -1);
            lua_pop(threadL, 1);
            return currentValue;
        }
        ref = luaL_ref(threadL, LUA_REGISTRYINDEX);
        t_lua.compiledRegistry[expression] = ref;
    } else {
        ref = it->second;
    }

    lua_rawgeti(threadL, LUA_REGISTRYINDEX, ref);
    int ret = lua_pcall(threadL, 0, 1, 0);

    if (ret != LUA_OK) {
        const char *errMsg = lua_tostring(threadL, -1);
        qWarning() << "[LuaHost] 式の評価エラー:" << QString::fromStdString(expression) << "->" << errMsg;
        lua_pop(threadL, 1);
        return currentValue;
    }

    if (lua_isnumber(threadL, -1) == 0) {
        lua_pop(threadL, 1);
        return currentValue;
    }

    double result = lua_tonumber(threadL, -1);
    lua_pop(threadL, 1);
    return result;
}

} // namespace zexium::Scripting
