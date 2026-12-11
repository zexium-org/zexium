#pragma once
#include <cstddef>
#include <cstdint>
#include <functional>
#include <type_traits>
#include <typeindex>
#include <utility>

namespace zexium::Tca {

/// Effect 取り消し ID。機能ごとの enum class の値を「型 + 値」で保持する。異なる enum 型の同値は別キー。
class CancelKey {
  public:
    template <class E>
        requires std::is_enum_v<E>
    CancelKey(E id) noexcept : m_type(typeid(E)), m_value(static_cast<std::intmax_t>(std::to_underlying(id))) {}

    friend auto operator==(const CancelKey &, const CancelKey &) noexcept -> bool = default;

    [[nodiscard]] auto hash() const noexcept -> std::size_t {
        const std::size_t typeHash = m_type.hash_code();
        const std::size_t valueHash = std::hash<std::intmax_t>{}(m_value);
        return typeHash ^ (valueHash + 0x9e3779b9U + (typeHash << 6U) + (typeHash >> 2U));
    }

  private:
    std::type_index m_type;
    std::intmax_t m_value;
};

namespace detail {
/// Effect への取り消し ID の付与。cancelInFlight が真なら、同 ID で実行中の処理を開始前に取り消す。
struct CancelBinding {
    CancelKey key;
    bool cancelInFlight;
};
} // namespace detail

} // namespace zexium::Tca

namespace std {
template <> struct hash<zexium::Tca::CancelKey> {
    [[nodiscard]] auto operator()(const zexium::Tca::CancelKey &key) const noexcept -> std::size_t { return key.hash(); }
};
} // namespace std
