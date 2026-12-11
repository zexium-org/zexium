#pragma once
#include <atomic>
#include <cstddef>
#include <functional>
#include <utility>
#include <vector>
#include <zexium/tca/cancel_key.hpp>

namespace zexium::Tca::detail {

/// 実行中の 1 処理の取り消しフラグ。cancelled のみ複数スレッドから参照される。keys は登録後に不変。
struct CancelToken {
    std::atomic<bool> cancelled{false};
    std::vector<CancelKey> keys;
};

/// 複数処理の完了待ち。メインスレッド専用。全員が arrive() した時点で onComplete を 1 回呼ぶ。
class Join {
  public:
    Join(std::size_t count, std::function<void()> onComplete) : m_remaining(count), m_onComplete(std::move(onComplete)) {}
    void arrive() {
        if (--m_remaining == 0 && m_onComplete)
            m_onComplete();
    }

  private:
    std::size_t m_remaining;
    std::function<void()> m_onComplete;
};

} // namespace zexium::Tca::detail
