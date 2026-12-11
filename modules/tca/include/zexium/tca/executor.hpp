#pragma once
#include <chrono>
#include <functional>

namespace zexium::Tca {

/// Store の実行基盤（クロージャ構造体。PLAN T5）。本番実装は live 層、テスト実装は TestScheduler。
struct Executor {
    using Task = std::move_only_function<void()>;
    using Duration = std::chrono::nanoseconds;

    /// メインスレッド以外で task を実行する。メインスレッドから呼ばれる。
    std::function<void(Task)> spawn;
    /// task をメインスレッドのキュー末尾へ積む。任意のスレッドから呼ばれる。
    std::function<void(Task)> post;
    /// 遅延後にメインスレッドで task を実行する。メインスレッドから呼ばれる。
    std::function<void(Duration, Task)> postAfter;
};

} // namespace zexium::Tca
