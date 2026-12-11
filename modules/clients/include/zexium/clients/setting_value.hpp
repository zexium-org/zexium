#pragma once
#include <algorithm>
#include <concepts>
#include <cstdint>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

namespace zexium::Clients {

class SettingValue;
using SettingArray = std::vector<SettingValue>;
/// 挿入順を保つキー値列。キーは一意（set() が維持する）。
using SettingObject = std::vector<std::pair<std::string, SettingValue>>;

/// JSON 相当の Qt 非依存な設定値。値型。monostate は null。
class SettingValue {
  public:
    using Storage = std::variant<std::monostate, bool, std::int64_t, double, std::string, SettingArray, SettingObject>;

    SettingValue() = default;

    template <class T>
        requires(!std::same_as<std::remove_cvref_t<T>, SettingValue> && std::constructible_from<Storage, T>)
    SettingValue(T &&value) : m_storage(std::forward<T>(value)) {}

    [[nodiscard]] auto storage() const noexcept -> const Storage & { return m_storage; }

    /// 保持する型が T なら参照、異なれば nullptr。
    template <class T> [[nodiscard]] auto get() const noexcept -> const T * { return std::get_if<T>(&m_storage); }

    friend auto operator==(const SettingValue &, const SettingValue &) -> bool = default;

  private:
    Storage m_storage;
};

/// key の値。無ければ nullptr。戻り値は object の変更まで有効。
[[nodiscard]] inline auto find(const SettingObject &object, std::string_view key) -> const SettingValue * {
    const auto entry = std::ranges::find_if(object, [key](const auto &item) { return item.first == key; });
    return entry == object.end() ? nullptr : &entry->second;
}

/// key を value へ設定する。既存キーは置換し、無ければ末尾へ追加する。
inline void set(SettingObject &object, std::string key, SettingValue value) {
    if (const auto entry = std::ranges::find_if(object, [&key](const auto &item) { return item.first == key; }); entry != object.end()) {
        entry->second = std::move(value);
        return;
    }
    object.emplace_back(std::move(key), std::move(value));
}

} // namespace zexium::Clients
