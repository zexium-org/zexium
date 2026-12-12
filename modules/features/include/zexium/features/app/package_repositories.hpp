#pragma once
#include <string>
#include <vector>
#include <zexium/features/settings/state.hpp>

namespace zexium::Features::App {

/// 設定 packageRepositoryUrls の文字列配列。無い、または配列でなければ空。文字列以外の要素は捨てる。
[[nodiscard]] auto packageRepositoryUrls(const Settings::State &settings) -> std::vector<std::string>;

} // namespace zexium::Features::App
