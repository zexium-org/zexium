#pragma once
#include <zexium/clients/environment_client.hpp>

namespace zexium::LiveQt {

/// 本番の EnvironmentClient。variable は qgetenv（空値は未設定扱い）、homeDirectory は QDir::homePath()、
/// listSeparator は QDir::listSeparator()。Qt のアプリケーションオブジェクトに依存しない。
[[nodiscard]] auto makeEnvironment() -> Clients::EnvironmentClient;

} // namespace zexium::LiveQt
