#include <cstdio>
#include <cstdlib>
#include <zexium/tca/dependencies.hpp>

namespace zexium::Tca::detail {

void reportMissingDependency(const std::type_info &type) noexcept {
    std::fprintf(stderr, "zexium::Tca: dependency not registered: %s\n", type.name());
    std::abort();
}

} // namespace zexium::Tca::detail
