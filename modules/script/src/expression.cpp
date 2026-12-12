#include <cstdio>
#include <lua.hpp>
#include <string>
#include <unordered_map>
#include <zexium/script/expression.hpp>

namespace zexium::Scripting {

static void setupLuaState(lua_State *L) {
    luaL_openlibs(L);

    lua_getglobal(L, "math");
    lua_setglobal(L, "m");

    const char *math_shortcuts = "sin = math.sin; cos = math.cos; tan = math.tan; "
                                 "abs = math.abs; max = math.max; min = math.min; "
                                 "floor = math.floor; ceil = math.ceil; pi = math.pi; "
                                 "random = math.random;";

    if (luaL_dostring(L, math_shortcuts) != LUA_OK) {
        std::fprintf(stderr, "[Expression] Lua 状態の初期化に失敗: %s\n", lua_tostring(L, -1));
        lua_pop(L, 1);
    }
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

auto evaluateExpression(const std::string &expression, double time, int index, double currentValue) -> double {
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
            std::fprintf(stderr, "[Expression] パースエラー: %s -> %s\n", expression.c_str(), lua_tostring(threadL, -1));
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
        std::fprintf(stderr, "[Expression] 式の評価エラー: %s -> %s\n", expression.c_str(), errMsg);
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
