#pragma once
#include <memory>

namespace zexium::Core {
class Context {
  public:
    static Context &instance() {
        static Context inst;
        return inst;
    }

  private:
    Context() = default;
};
} // namespace zexium::Core
