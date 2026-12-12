#pragma once
#include <optional>
#include <variant>
#include <zexium/features/about/state.hpp>
#include <zexium/features/system_settings/state.hpp>
#include <zexium/tca/overloaded.hpp>

namespace zexium::Features::App {

/// 提示中の画面（PLAN T8）。ルートの destination が保持し、WindowHost が観測してウィンドウを開閉する。
using Destination = std::variant<About::State, SystemSettings::State>;

/// 提示中の画面の種類。View 層が変化を検知する射影として使う。
enum class DestinationKind { none, about, systemSettings };

[[nodiscard]] inline auto kindOf(const std::optional<Destination> &destination) -> DestinationKind {
    if (!destination.has_value())
        return DestinationKind::none;
    return std::visit(Tca::Overloaded{
                          [](const About::State &) { return DestinationKind::about; },
                          [](const SystemSettings::State &) { return DestinationKind::systemSettings; },
                      },
                      *destination);
}

} // namespace zexium::Features::App
