#pragma once
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <variant>

namespace zexium::Core {

/// パラメータ値。monostate は「値なし」。
using ParamValue = std::variant<std::monostate, bool, std::int64_t, double, std::string>;
using ParamMap = std::map<std::string, ParamValue, std::less<>>;

/// 数値として解釈できる場合のみ値を返す。bool は 0 / 1。文字列は変換しない。
[[nodiscard]] constexpr auto toDouble(const ParamValue &value) noexcept -> std::optional<double> {
    if (const auto *number = std::get_if<double>(&value))
        return *number;
    if (const auto *integer = std::get_if<std::int64_t>(&value))
        return static_cast<double>(*integer);
    if (const auto *flag = std::get_if<bool>(&value))
        return *flag ? 1.0 : 0.0;
    return std::nullopt;
}

} // namespace zexium::Core
