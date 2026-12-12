#include <utility>
#include <variant>
#include <zexium/features/export_video/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::ExportVideo {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;

enum class CancelId { encode };

/// 書き出しを補助スレッドで実行する。取り消し後の Action 投入は Store が捨てるため、結末は CancelTapped の Reducer が確定する。
[[nodiscard]] auto encodeEffect(Clients::ExportRequest request, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([encoder = dependencies.get<Clients::EncoderClient>(), request = std::move(request)](Tca::Send<Action> send) {
                auto result = encoder.run(
                    request, [&send](Clients::ExportProgress progress) { send(Action{ProgressReported{progress}}); }, [&send] { return send.cancelled(); });
                if (result)
                    send(Action{ExportSucceeded{}});
                else
                    send(Action{ExportFailed{std::move(result).error()}});
            })
        .cancellable(CancelId::encode);
}

[[nodiscard]] auto outcomeOf(const Clients::ExportError &error) -> Outcome {
    if (error.kind == Clients::ExportError::Kind::cancelled)
        return Outcome{.kind = Outcome::Kind::cancelled, .failure = std::nullopt, .detail = error.detail};
    return Outcome{.kind = Outcome::Kind::failed, .failure = error.kind, .detail = error.detail};
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](ExportTapped tapped) -> Effect {
                              if (state.isExporting)
                                  return Effect::none();
                              state = State{.isExporting = true, .doneFrames = 0, .totalFrames = 0, .outcome = std::nullopt};
                              return encodeEffect(std::move(tapped.request), dependencies);
                          },
                          [&](const CancelTapped &) -> Effect {
                              if (!state.isExporting)
                                  return Effect::none();
                              state.isExporting = false;
                              state.outcome = Outcome{.kind = Outcome::Kind::cancelled, .failure = std::nullopt, .detail = {}};
                              return Effect::cancel(CancelId::encode);
                          },
                          [&](const ProgressReported &reported) -> Effect {
                              if (state.isExporting) {
                                  state.doneFrames = reported.progress.doneFrames;
                                  state.totalFrames = reported.progress.totalFrames;
                              }
                              return Effect::none();
                          },
                          [&](const ExportSucceeded &) -> Effect {
                              state.isExporting = false;
                              state.outcome = Outcome{.kind = Outcome::Kind::succeeded, .failure = std::nullopt, .detail = {}};
                              return Effect::none();
                          },
                          [&](const ExportFailed &failed) -> Effect {
                              state.isExporting = false;
                              state.outcome = outcomeOf(failed.error);
                              return Effect::none();
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::ExportVideo
