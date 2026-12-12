#include <QByteArray>
#include <QDir>
#include <QString>
#include <optional>
#include <string>
#include <string_view>
#include <zexium/live/qt/environment.hpp>

namespace zexium::LiveQt {

namespace {

[[nodiscard]] auto readVariable(std::string_view name) -> std::optional<std::string> {
    const std::string key{name};
    const QByteArray value = qgetenv(key.c_str());
    if (value.isEmpty())
        return std::nullopt;
    return QString::fromLocal8Bit(value).toStdString();
}

} // namespace

auto makeEnvironment() -> Clients::EnvironmentClient {
    return Clients::EnvironmentClient{
        .variable = readVariable,
        .homeDirectory = [] { return QDir::homePath().toStdString(); },
        .listSeparator = QDir::listSeparator().toLatin1(),
    };
}

} // namespace zexium::LiveQt
