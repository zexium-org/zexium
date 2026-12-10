#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <zexium/core/identified_vector.hpp>
#include <zexium/core/ids.hpp>

using namespace zexium::Core;

namespace {
struct Item {
    ClipId id{};
    int value = 0;
    friend auto operator==(const Item &, const Item &) -> bool = default;
};
using Items = IdentifiedVector<ClipId, Item>;

auto makeItems() -> Items {
    Items items;
    CHECK(items.insert({ClipId{1}, 10}));
    CHECK(items.insert({ClipId{2}, 20}));
    CHECK(items.insert({ClipId{3}, 30}));
    return items;
}
} // namespace

TEST_CASE("insert rejects duplicate ids and keeps the original") {
    Items items = makeItems();
    CHECK_FALSE(items.insert({ClipId{2}, 99}));
    CHECK(items.size() == 3);
    CHECK(items.find(ClipId{2})->value == 20);
}

TEST_CASE("find returns nullptr for unknown ids") {
    const Items items = makeItems();
    CHECK(items.find(ClipId{9}) == nullptr);
    CHECK_FALSE(items.contains(ClipId{9}));
    CHECK_FALSE(items.revision(ClipId{9}).has_value());
}

TEST_CASE("erase preserves order and re-indexes later elements") {
    Items items = makeItems();
    CHECK(items.erase(ClipId{1}));
    CHECK_FALSE(items.erase(ClipId{1}));
    REQUIRE(items.size() == 2);
    CHECK(items.items()[0].id == ClipId{2});
    CHECK(items.items()[1].id == ClipId{3});
    CHECK(items.find(ClipId{3})->value == 30);
    CHECK(items.find(ClipId{2})->value == 20);
}

TEST_CASE("modify applies the change and bumps only that element revision") {
    Items items = makeItems();
    CHECK(items.modify(ClipId{2}, [](Item &item) { item.value = 21; }));
    CHECK(items.find(ClipId{2})->value == 21);
    CHECK(items.revision(ClipId{2}) == 1U);
    CHECK(items.revision(ClipId{1}) == 0U);
    CHECK_FALSE(items.modify(ClipId{9}, [](Item &) {}));
}

TEST_CASE("structure revision changes on insert, erase and clear only") {
    Items items;
    const auto initial = items.structureRevision();
    CHECK(items.insert({ClipId{1}, 1}));
    const auto afterInsert = items.structureRevision();
    CHECK(afterInsert > initial);
    CHECK(items.modify(ClipId{1}, [](Item &item) { item.value = 2; }));
    CHECK(items.structureRevision() == afterInsert);
    CHECK(items.erase(ClipId{1}));
    CHECK(items.structureRevision() > afterInsert);
    const auto afterErase = items.structureRevision();
    items.clear();
    CHECK(items.structureRevision() > afterErase);
    CHECK(items.empty());
}

TEST_CASE("equality compares elements and ignores revisions") {
    Items lhs = makeItems();
    const Items rhs = makeItems();
    CHECK(lhs == rhs);
    CHECK(lhs.modify(ClipId{1}, [](Item &) {}));
    CHECK(lhs == rhs);
    CHECK(lhs.modify(ClipId{1}, [](Item &item) { item.value = 11; }));
    CHECK_FALSE(lhs == rhs);
}
