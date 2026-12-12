#include <algorithm>
#include <utility>
#include <variant>
#include <zexium/features/media/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::Media {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;

[[nodiscard]] auto find(State &state, const std::string &path) -> Asset * {
    const auto entry = std::ranges::find(state.assets, path, &Asset::path);
    return entry == state.assets.end() ? nullptr : &*entry;
}

[[nodiscard]] auto probeEffect(std::string path, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([media = dependencies.get<Clients::MediaClient>(), path = std::move(path)](Tca::Send<Action> send) {
        auto result = media.probe(path);
        if (result)
            send(Action{ProbeFinished{path, *std::move(result)}});
        else
            send(Action{ProbeFailed{path, std::move(result).error()}});
    });
}

} // namespace

auto findAsset(const State &state, const std::string &path) -> const Asset * {
    const auto entry = std::ranges::find(state.assets, path, &Asset::path);
    return entry == state.assets.end() ? nullptr : &*entry;
}

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](ImportRequested requested) -> Effect {
                              if (Asset *existing = find(state, requested.path)) {
                                  if (!existing->error.has_value())
                                      return Effect::none();
                                  existing->error.reset();
                              } else {
                                  state.assets.push_back(Asset{.path = requested.path, .info = std::nullopt, .error = std::nullopt});
                              }
                              return probeEffect(std::move(requested.path), dependencies);
                          },
                          [&](const AssetRemoved &removed) -> Effect {
                              std::erase_if(state.assets, [&](const Asset &asset) { return asset.path == removed.path; });
                              return Effect::none();
                          },
                          [&](ProbeFinished finished) -> Effect {
                              if (Asset *asset = find(state, finished.path); asset != nullptr && asset->isProbing())
                                  asset->info = std::move(finished.info);
                              return Effect::none();
                          },
                          [&](ProbeFailed failed) -> Effect {
                              if (Asset *asset = find(state, failed.path); asset != nullptr && asset->isProbing())
                                  asset->error = std::move(failed.error);
                              return Effect::none();
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::Media
