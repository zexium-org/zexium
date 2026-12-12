#include <zexium/clients/setting_value.hpp>
#include <zexium/features/app/package_repositories.hpp>

namespace zexium::Features::App {

auto packageRepositoryUrls(const Settings::State &settings) -> std::vector<std::string> {
    std::vector<std::string> urls;
    const Clients::SettingValue *value = Clients::find(settings.values, "packageRepositoryUrls");
    const auto *array = value != nullptr ? value->get<Clients::SettingArray>() : nullptr;
    if (array == nullptr)
        return urls;
    for (const Clients::SettingValue &item : *array)
        if (const auto *url = item.get<std::string>())
            urls.push_back(*url);
    return urls;
}

} // namespace zexium::Features::App
