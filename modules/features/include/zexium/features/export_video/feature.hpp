#pragma once
#include <zexium/features/export_video/action.hpp>
#include <zexium/features/export_video/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::ExportVideo {

/// 書き出しの Reducer。エンコードは EncoderClient（Dependencies）経由の Effect のみ。実装は src/export_video/export_feature.cpp。
struct Feature {
    using State = ExportVideo::State;
    using Action = ExportVideo::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::ExportVideo
