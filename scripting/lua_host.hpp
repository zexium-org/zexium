#pragma once

#include <lua.hpp>
#include <string>

namespace zexium::Scripting {

class LuaHost {
  public:
    static LuaHost &instance();
    ~LuaHost();

    static double evaluate(const std::string &expression, double time, int index, double currentValue);

  private:
    LuaHost();
    void initialize();
    lua_State *L;

    LuaHost(const LuaHost &) = delete;
    LuaHost &operator=(const LuaHost &) = delete;
};

} // namespace zexium::Scripting
