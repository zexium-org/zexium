#include <algorithm>
#include <cctype>
#include <charconv>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include <zexium/features/packages/state.hpp>

namespace zexium::Features::Packages {

namespace {

[[nodiscard]] auto withoutPrefix(std::string_view version) -> std::string_view { return version.starts_with('v') ? version.substr(1) : version; }

[[nodiscard]] auto split(std::string_view text) -> std::vector<std::string_view> {
    std::vector<std::string_view> parts;
    while (true) {
        const std::size_t dot = text.find('.');
        parts.push_back(text.substr(0, dot));
        if (dot == std::string_view::npos)
            return parts;
        text.remove_prefix(dot + 1);
    }
}

[[nodiscard]] auto toNumber(std::string_view part) -> std::optional<int> {
    int value = 0;
    const auto [end, error] = std::from_chars(part.data(), part.data() + part.size(), value);
    if (error != std::errc{} || end != part.data() + part.size())
        return std::nullopt;
    return value;
}

[[nodiscard]] auto sign(auto difference) -> int { return difference < 0 ? -1 : (difference > 0 ? 1 : 0); }

[[nodiscard]] auto toLowerAscii(std::string_view text) -> std::string {
    std::string lowered{text};
    std::ranges::transform(lowered, lowered.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return lowered;
}

} // namespace

auto compareVersions(std::string_view a, std::string_view b) -> int {
    if (a == b)
        return 0;
    const auto partsA = split(withoutPrefix(a));
    const auto partsB = split(withoutPrefix(b));
    for (std::size_t i = 0; i < std::min(partsA.size(), partsB.size()); ++i) {
        const auto numberA = toNumber(partsA[i]);
        const auto numberB = toNumber(partsB[i]);
        const int order = numberA && numberB ? sign(*numberA - *numberB) : sign(partsA[i].compare(partsB[i]));
        if (order != 0)
            return order;
    }
    return sign(static_cast<int>(partsA.size()) - static_cast<int>(partsB.size()));
}

auto hasUpdate(const Package &package) -> bool { return !package.installedVersion.empty() && !package.latestVersion.empty() && compareVersions(package.latestVersion, package.installedVersion) > 0; }

auto searchPackages(const State &state, std::string_view query) -> std::vector<const Package *> {
    const std::string needle = toLowerAscii(query);
    std::vector<const Package *> matches;
    for (const Package &package : state.packages)
        if (needle.empty() || toLowerAscii(package.displayName).contains(needle) || toLowerAscii(package.id).contains(needle))
            matches.push_back(&package);
    return matches;
}

} // namespace zexium::Features::Packages
