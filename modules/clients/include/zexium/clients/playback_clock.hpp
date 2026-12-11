#pragma once
#include <chrono>
#include <functional>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// 再生クロック Client。時刻の取得とスリープは本 Client のみが行う（PLAN T3）。
/// Effect での使用: Effect::run([clock](Send<A> send) { clock.run(period, [&] { return send.cancelled(); }, [&](auto elapsed) { send(Ticked{elapsed}); }); })
///     .cancellable(CancelId::playback, true)
struct PlaybackClock {
    using Duration = std::chrono::nanoseconds;
    using Cancelled = std::function<bool()>;
    /// elapsed: run() 開始からの経過時間。単調増加。
    using Tick = std::function<void(Duration elapsed)>;
    using Run = std::function<void(Duration period, const Cancelled &cancelled, const Tick &onTick)>;

    /// period 周期で onTick を呼ぶ。cancelled() が真になった時点で戻る。period <= 0 は即時に戻る。補助スレッド専用（ブロックする）。
    Run run;

    [[nodiscard]] static auto testValue() -> PlaybackClock { return PlaybackClock{.run = unimplemented<Run>("PlaybackClock.run")}; }
};

} // namespace zexium::Clients
