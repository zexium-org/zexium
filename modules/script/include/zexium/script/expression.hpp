#pragma once
#include <string>

namespace zexium::Scripting {

/// Lua 式 expression を評価して数値を返す。Qt 非依存、状態を共有しない（Lua 状態はスレッドごと）。任意のスレッドから呼べる。
/// 式から参照できる変数: time、t（秒）、index、value、v（currentValue）。数学関数は m.* と sin、cos 等の短縮名。
/// 構文エラー、実行時エラー、数値以外の結果では currentValue を返し、診断を stderr へ出力する。
[[nodiscard]] auto evaluateExpression(const std::string &expression, double time, int index, double currentValue) -> double;

} // namespace zexium::Scripting
