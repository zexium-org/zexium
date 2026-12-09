#include "shader_loader.hpp"
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QLoggingCategory>

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcShaderLoader, "zexium.composite.shader")

namespace {

auto commonShaderDirectory() -> QString {
    QString base = QCoreApplication::applicationDirPath();
    const QString macResources = QDir(base + QStringLiteral("/../Resources")).canonicalPath();
    if (!macResources.isEmpty()) {
        base = macResources;
    } else if (base.endsWith(QStringLiteral("/bin"))) {
        base.chop(4);
    }
    return base + QStringLiteral("/common/shaders/");
}

} // namespace

auto loadCommonShader(QLatin1StringView name) -> std::optional<QShader> {
    QFile file(commonShaderDirectory() + QString(name) + QStringLiteral(".qsb"));
    if (!file.open(QIODevice::ReadOnly)) {
        qCWarning(lcShaderLoader) << "cannot open shader" << file.fileName();
        return std::nullopt;
    }
    QShader shader = QShader::fromSerialized(file.readAll());
    if (!shader.isValid()) {
        qCWarning(lcShaderLoader) << "invalid shader" << file.fileName();
        return std::nullopt;
    }
    return shader;
}

} // namespace zexium::UI
