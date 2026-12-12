#pragma once
#include <chrono>
#include <cmath>
#include <string>

namespace zexium::Features::Transport {

/// 再生位置の状態。再生中の現在フレームは playStartFrame と clock の経過時間から導出する。
struct State {
    int currentFrame = 0;
    bool isPlaying = false;
    double playbackSpeed = 1.0;
    double fps = 60.0;
    int totalFrames = 0;
    /// 再生クロックの起点フレーム。再生開始、シーク、速度変更のたびに現在フレームへ更新する。
    int playStartFrame = 0;
    /// スクラブ開始時に再生中だったか。スクラブ終了で再生を再開する。
    bool resumeAfterScrub = false;
    /// 直前のスクラブ位置。-1 は未設定。
    int lastScrubFrame = -1;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string {
        return "frame=" + std::to_string(currentFrame) + " playing=" + (isPlaying ? "true" : "false") + " speed=" + std::to_string(playbackSpeed) + " fps=" + std::to_string(fps) + " total=" + std::to_string(totalFrames);
    }
};

} // namespace zexium::Features::Transport
