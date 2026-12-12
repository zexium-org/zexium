#pragma once
#include <zexium/clients/script_client.hpp>

namespace zexium::LiveScript {

/// 式評価（Lua）の本番実装。ScriptClient::Evaluate を返す。Qt 非依存、任意のスレッドから呼べる。
[[nodiscard]] auto makeEvaluate() -> Clients::ScriptClient::Evaluate;

} // namespace zexium::LiveScript
