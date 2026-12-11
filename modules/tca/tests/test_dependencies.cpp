#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <string>
#include <zexium/tca/dependencies.hpp>

using namespace zexium::Tca;

namespace {
struct ClientA {
    int value;
};
struct ClientB {
    std::string name;
};
} // namespace

TEST_CASE("get returns the registered client") {
    const auto dependencies = Dependencies{}.with(ClientA{7}).with(ClientB{"b"});
    CHECK(dependencies.get<ClientA>().value == 7);
    CHECK(dependencies.get<ClientB>().name == "b");
}

TEST_CASE("contains reflects registration") {
    const auto dependencies = Dependencies{}.with(ClientA{1});
    CHECK(dependencies.contains<ClientA>());
    CHECK_FALSE(dependencies.contains<ClientB>());
}

TEST_CASE("with overrides in the derived copy and leaves the source unchanged") {
    const auto base = Dependencies{}.with(ClientA{1});
    const auto derived = base.with(ClientA{2});
    CHECK(base.get<ClientA>().value == 1);
    CHECK(derived.get<ClientA>().value == 2);
}
