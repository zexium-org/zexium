#pragma once
#include <memory>
#include <typeindex>
#include <typeinfo>
#include <unordered_map>
#include <utility>

namespace zexium::Tca {

namespace detail {
/// 未登録の依存の取得は合成ミス。型名を stderr へ出力して異常終了する。
[[noreturn]] void reportMissingDependency(const std::type_info &type) noexcept;
} // namespace detail

/// 型をキーにした Client コンテナ（PLAN T5）。不変値。with() は派生コピーを返す。
/// get() の参照は Dependencies の生存期間のみ有効。非同期処理へ渡す Client は値でコピーすること。
class Dependencies {
  public:
    /// T の Client を登録（同型は上書き）した派生を返す。元の Dependencies は不変。
    template <class T> [[nodiscard]] auto with(T client) const -> Dependencies {
        Dependencies derived = *this;
        derived.m_entries.insert_or_assign(std::type_index{typeid(T)}, std::make_shared<T>(std::move(client)));
        return derived;
    }

    template <class T> [[nodiscard]] auto contains() const -> bool { return m_entries.contains(std::type_index{typeid(T)}); }

    /// 未登録なら異常終了（reportMissingDependency）。戻り値は非 null の参照。
    template <class T> [[nodiscard]] auto get() const -> const T & {
        const auto entry = m_entries.find(std::type_index{typeid(T)});
        if (entry == m_entries.end())
            detail::reportMissingDependency(typeid(T));
        return *static_cast<const T *>(entry->second.get());
    }

  private:
    std::unordered_map<std::type_index, std::shared_ptr<const void>> m_entries;
};

} // namespace zexium::Tca
