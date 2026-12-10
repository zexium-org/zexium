#pragma once
#include <compare>
#include <concepts>
#include <cstddef>
#include <functional>

namespace zexium::Core {

/// Tag で区別される整数ラッパー。異なる Tag 同士の代入・比較・演算はコンパイルエラーになる。
template <class Tag, std::integral Rep = int> class StrongInt {
  public:
    using ValueType = Rep;

    constexpr StrongInt() noexcept = default;
    constexpr explicit StrongInt(Rep value) noexcept : m_value(value) {}

    [[nodiscard]] constexpr auto value() const noexcept -> Rep { return m_value; }

    friend constexpr auto operator==(const StrongInt &, const StrongInt &) noexcept -> bool = default;
    friend constexpr auto operator<=>(const StrongInt &, const StrongInt &) noexcept -> std::strong_ordering = default;

  private:
    Rep m_value{};
};

} // namespace zexium::Core

namespace std {
template <class Tag, class Rep> struct hash<zexium::Core::StrongInt<Tag, Rep>> {
    [[nodiscard]] auto operator()(const zexium::Core::StrongInt<Tag, Rep> &id) const noexcept -> std::size_t { return std::hash<Rep>{}(id.value()); }
};
} // namespace std
