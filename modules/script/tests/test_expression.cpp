#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <cmath>
#include <doctest/doctest.h>
#include <thread>
#include <zexium/script/expression.hpp>

using zexium::Scripting::evaluateExpression;

TEST_CASE("constants, variables and arithmetic") {
    CHECK(evaluateExpression("42", 0.0, 0, 0.0) == 42.0);
    CHECK(evaluateExpression("3.14", 1.0, 0, 0.0) == 3.14);
    CHECK(evaluateExpression("time", 5.0, 0, 0.0) == 5.0);
    CHECK(evaluateExpression("t", 5.0, 0, 0.0) == 5.0);
    CHECK(evaluateExpression("index", 0.0, 7, 0.0) == 7.0);
    CHECK(evaluateExpression("value", 0.0, 0, 3.14) == 3.14);
    CHECK(evaluateExpression("v", 0.0, 0, 2.71) == 2.71);
    CHECK(evaluateExpression("2 + 2 * 3", 0.0, 0, 0.0) == 8.0);
    CHECK(evaluateExpression("(2 + 2) * 3", 0.0, 0, 0.0) == 12.0);
    CHECK(evaluateExpression("time * index + value", 2.0, 3, 10.0) == 16.0);
    CHECK(evaluateExpression("1e12 + 1e12", 0.0, 0, 0.0) == 2e12);
    CHECK(evaluateExpression("#{1,2,3}", 0.0, 0, 0.0) == 3.0);
}

TEST_CASE("math functions") {
    CHECK(std::abs(evaluateExpression("sin(pi/2)", 0.0, 0, 0.0) - 1.0) < 0.001);
    CHECK(evaluateExpression("m.cos(0)", 0.0, 0, 0.0) == 1.0);
    CHECK(evaluateExpression("m.cos(0)", 0.0, 0, 0.0) == 1.0);
    CHECK(evaluateExpression("m.sqrt(16)", 0.0, 0, 0.0) == 4.0);
    CHECK(evaluateExpression("m.pow(2, 10)", 0.0, 0, 0.0) == 1024.0);
    CHECK(std::abs(evaluateExpression("m.log(m.exp(3))", 0.0, 0, 0.0) - 3.0) < 0.001);
    CHECK(evaluateExpression("value + sin(time) * index", 0.0, 2, 10.0) == 10.0);
}

TEST_CASE("failures fall back to the current value or follow Lua numeric semantics") {
    CHECK(evaluateExpression("this is not valid lua", 0.0, 0, 99.0) == 99.0);
    CHECK(evaluateExpression("'text'", 0.0, 0, 7.0) == 7.0);
    CHECK(std::isinf(evaluateExpression("1 / 0", 0.0, 0, 0.0)));
    CHECK(std::isnan(evaluateExpression("0 / 0", 0.0, 0, 0.0)));
    CHECK(evaluateExpression("tonumber('42')", 0.0, 0, 0.0) == 42.0);
    CHECK(evaluateExpression("tonumber('hello')", 1.0, 2, 5.0) == 5.0);
}

TEST_CASE("each thread evaluates independently") {
    double fromThread = 0.0;
    std::thread worker([&fromThread] { fromThread = evaluateExpression("index * 2", 0.0, 21, 0.0); });
    worker.join();
    CHECK(fromThread == 42.0);
    CHECK(evaluateExpression("index * 2", 0.0, 4, 0.0) == 8.0);
}
