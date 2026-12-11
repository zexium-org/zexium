#include <cstdio>
#include <cstdlib>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients::detail {

void reportUnimplemented(const char *name) noexcept {
    std::fprintf(stderr, "zexium::Clients: unimplemented client operation called: %s\n", name);
    std::abort();
}

} // namespace zexium::Clients::detail
