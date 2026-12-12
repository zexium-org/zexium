#pragma once
#include <zexium/features/packages/action.hpp>
#include <zexium/features/packages/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::Packages {

/// パッケージ管理の Reducer。入出力は PackageClient（Dependencies）経由の Effect のみ。実装は src/packages/packages_feature.cpp。
struct Feature {
    using State = Packages::State;
    using Action = Packages::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::Packages
