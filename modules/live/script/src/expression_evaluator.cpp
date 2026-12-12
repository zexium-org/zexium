#include <zexium/live/script/expression_evaluator.hpp>
#include <zexium/script/expression.hpp>

namespace zexium::LiveScript {

auto makeEvaluate() -> Clients::ScriptClient::Evaluate {
    return [](const std::string &expression, double time, int index, double currentValue) { return Scripting::evaluateExpression(expression, time, index, currentValue); };
}

} // namespace zexium::LiveScript
