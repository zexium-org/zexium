#pragma once
#include <cassert>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <span>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

namespace zexium::Core {

/// T は ID 型 Id の公開メンバ `id` を持つ。
template <class T, class Id>
concept Identified = requires(const T &item) {
    { item.id } -> std::convertible_to<Id>;
};

/// 挿入順を保つ ID 付きコンテナ。ID の一意性と、要素ごとのリビジョンを管理する。
/// 要素の変更は modify() のみ。読み取りは const 参照とポインタで行い、ポインタは次の変更操作まで有効。
template <class Id, Identified<Id> T> class IdentifiedVector {
  public:
    using value_type = T;
    using const_iterator = typename std::vector<T>::const_iterator;

    [[nodiscard]] auto empty() const noexcept -> bool { return m_items.empty(); }
    [[nodiscard]] auto size() const noexcept -> std::size_t { return m_items.size(); }
    [[nodiscard]] auto begin() const noexcept -> const_iterator { return m_items.begin(); }
    [[nodiscard]] auto end() const noexcept -> const_iterator { return m_items.end(); }
    [[nodiscard]] auto items() const noexcept -> std::span<const T> { return m_items; }
    [[nodiscard]] auto contains(Id id) const -> bool { return m_index.contains(id); }

    /// 非所有ポインタ。該当なしは nullptr。次の変更操作で無効になる。
    [[nodiscard]] auto find(Id id) const -> const T * {
        const auto it = m_index.find(id);
        return it == m_index.end() ? nullptr : &m_items[it->second];
    }

    /// 要素のリビジョン。modify() ごとに増える。該当なしは nullopt。
    [[nodiscard]] auto revision(Id id) const -> std::optional<std::uint64_t> {
        const auto it = m_index.find(id);
        return it == m_index.end() ? std::nullopt : std::optional{m_revisions[it->second]};
    }

    /// 構造リビジョン。insert / erase / clear ごとに増える。
    [[nodiscard]] auto structureRevision() const noexcept -> std::uint64_t { return m_structureRevision; }

    /// ID が重複する場合は変更せず false。
    [[nodiscard]] auto insert(T item) -> bool {
        const Id id = item.id;
        if (m_index.contains(id))
            return false;
        m_index.emplace(id, m_items.size());
        m_items.push_back(std::move(item));
        m_revisions.push_back(0);
        ++m_structureRevision;
        return true;
    }

    auto erase(Id id) -> bool {
        const auto it = m_index.find(id);
        if (it == m_index.end())
            return false;
        const std::size_t position = it->second;
        m_items.erase(m_items.begin() + static_cast<std::ptrdiff_t>(position));
        m_revisions.erase(m_revisions.begin() + static_cast<std::ptrdiff_t>(position));
        m_index.erase(it);
        for (std::size_t i = position; i < m_items.size(); ++i)
            m_index[m_items[i].id] = i;
        ++m_structureRevision;
        return true;
    }

    void clear() noexcept {
        m_items.clear();
        m_revisions.clear();
        m_index.clear();
        ++m_structureRevision;
    }

    /// fn(T&) を適用してリビジョンを進める。fn は id を変更してはならない。該当なしは false。
    template <std::invocable<T &> Fn> auto modify(Id id, Fn &&fn) -> bool {
        const auto it = m_index.find(id);
        if (it == m_index.end())
            return false;
        T &item = m_items[it->second];
        std::invoke(std::forward<Fn>(fn), item);
        assert(static_cast<Id>(item.id) == id && "modify() must not change the element id");
        ++m_revisions[it->second];
        return true;
    }

    /// 要素のみを比較する（リビジョンは比較しない）。
    friend auto operator==(const IdentifiedVector &lhs, const IdentifiedVector &rhs) -> bool { return lhs.m_items == rhs.m_items; }

  private:
    std::vector<T> m_items;
    std::vector<std::uint64_t> m_revisions;
    std::unordered_map<Id, std::size_t> m_index;
    std::uint64_t m_structureRevision = 0;
};

} // namespace zexium::Core
