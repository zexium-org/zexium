#pragma once
#include <zexium/clients/playback_clock.hpp>

namespace zexium::LiveSystem {

/// std::chrono::steady_clock と sleep_until による PlaybackClock。
/// 発火時刻は開始時刻からの周期の倍数でドリフトしない。処理が遅れた場合は欠落した周期を飛ばし、追い込み発火はしない。
[[nodiscard]] auto makePlaybackClock() -> Clients::PlaybackClock;

} // namespace zexium::LiveSystem
