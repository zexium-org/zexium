#include <zexium/ui/shader_loader.hpp>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QLoggingCategory>

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcShaderLoader, "zexium.composite.shader")

namespace {

auto assetDirectory() -> QString {
    QString base = QCoreApplication::applicationDirPath();
    const QString macResources = QDir(base + QStringLiteral("/../Resources")).canonicalPath();
    if (!macResources.isEmpty()) {
        base = macResources;
    } else if (base.endsWith(QStringLiteral("/bin"))) {
        base.chop(4);
    }
    return base;
}

auto loadShader(QLatin1StringView subdirectory, QLatin1StringView name) -> std::optional<QShader> {
    QFile file(assetDirectory() + QLatin1Char('/') + QString(subdirectory) + QLatin1Char('/') + QString(name) + QStringLiteral(".qsb"));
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

} // namespace

auto loadCommonShader(QLatin1StringView name) -> std::optional<QShader> { return loadShader(QLatin1StringView("common/shaders"), name); }

auto loadEffectShader(QLatin1StringView name) -> std::optional<QShader> { return loadShader(QLatin1StringView("effects"), name); }

} // namespace zexium::UI
