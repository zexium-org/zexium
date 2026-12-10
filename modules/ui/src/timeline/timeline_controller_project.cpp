#include <QCoreApplication>
#include <QFile>
#include <QFileInfo>
#include <QSet>
#include <QUrl>
#include <zexium/engine/plugin/audio_plugin_manager.hpp>
#include <zexium/legacy/effect_registry.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/ui/legacy/project_serializer.hpp>
#include <zexium/ui/project_service.hpp>
#include <zexium/ui/timeline_controller.hpp>
#include <zexium/ui/timeline_service.hpp>

namespace zexium::UI {

namespace {
void addRecentProject(const QString &fileUrl, ProjectService *project) {
    if (fileUrl.isEmpty() || !project)
        return;

    QString path = QUrl(fileUrl).toLocalFile();
    if (path.isEmpty()) {
        path = fileUrl;
    }
    QString name = QFileInfo(path).fileName();

    auto &settingsManager = zexium::Core::SettingsManager::instance();
    QVariantList recentList = settingsManager.value(QStringLiteral("recentProjects"), QVariantList()).toList();

    QVariantList newList;
    QVariantMap newEntry;
    newEntry[QStringLiteral("name")] = name;
    newEntry[QStringLiteral("path")] = path;
    newEntry[QStringLiteral("width")] = project->width();
    newEntry[QStringLiteral("height")] = project->height();
    newEntry[QStringLiteral("fps")] = project->fps();

    newList.append(newEntry);

    for (const auto &val : recentList) {
        QVariantMap entry = val.toMap();
        if (entry.value(QStringLiteral("path")).toString() != path) {
            newList.append(entry);
        }
    }

    int maxRecent = settingsManager.value(QStringLiteral("recentProjectMaxCount"), 10).toInt();
    while (newList.size() > maxRecent) {
        newList.removeLast();
    }

    settingsManager.setValue(QStringLiteral("recentProjects"), newList);
    settingsManager.save();
}
} // namespace

auto TimelineController::saveProject(const QString &fileUrl) -> bool {
    QString targetUrl = fileUrl.isEmpty() ? m_currentProjectUrl : fileUrl;

    if (targetUrl.isEmpty()) {
        emit errorOccurred(tr("保存先のファイルパスが不明です"));
        return false;
    }

    QString error;
    bool result = zexium::Core::ProjectSerializer::save(targetUrl, m_timeline, m_project, &error);

    if (result) {
        m_currentProjectUrl = targetUrl;
        m_timeline->undoStack()->setClean();
        emit currentProjectUrlChanged();
        emit hasUnsavedChangesChanged();
        addRecentProject(targetUrl, m_project);
    } else {
        emit errorOccurred(error);
    }
    return result;
}

auto TimelineController::loadProject(const QString &fileUrl) -> bool {
    QString error;
    bool result = zexium::Core::ProjectSerializer::load(fileUrl, m_timeline, m_project, &error);

    if (result) {
        m_currentProjectUrl = fileUrl;
        m_timeline->undoStack()->setClean();
        emit currentProjectUrlChanged();
        emit hasUnsavedChangesChanged();
        addRecentProject(fileUrl, m_project);
    } else {
        emit errorOccurred(error);
    }
    return result;
}

namespace {
void insertIntoCategoryTree(QVariantList &list, const QStringList &path, const QVariantMap &item) {
    if (path.isEmpty()) {
        list.append(item);
        return;
    }

    QString currentCategory = path.first();
    int foundIdx = -1;
    for (int i = 0; i < list.size(); ++i) {
        QVariantMap node = list[i].toMap();
        if (node.value(QStringLiteral("isCategory")).toBool() && node.value(QStringLiteral("title")).toString() == currentCategory) {
            foundIdx = i;
            break;
        }
    }

    QVariantMap categoryNode;
    QVariantList children;
    if (foundIdx >= 0) {
        categoryNode = list[foundIdx].toMap();
        children = categoryNode.value(QStringLiteral("children")).toList();
    } else {
        categoryNode.insert(QStringLiteral("isCategory"), true);
        categoryNode.insert(QStringLiteral("title"), currentCategory);
    }

    insertIntoCategoryTree(children, path.mid(1), item);
    categoryNode.insert(QStringLiteral("children"), children);

    if (foundIdx >= 0) {
        list[foundIdx] = categoryNode;
    } else {
        list.append(categoryNode);
    }
}
} // namespace

auto TimelineController::getAvailableEffects() -> QVariantList {
    QVariantList list;
    const auto effects = zexium::Core::EffectRegistry::instance().getAllEffects();
    for (const auto &meta : effects) {
        if (meta.kind != "effect") {
            continue;
        }
        QVariantMap m;
        m.insert(QStringLiteral("id"), meta.id);
        m.insert(QStringLiteral("name"), meta.name);

        for (const QString &categoryPath : meta.categories) {
            QStringList pathTokens = categoryPath.split(QStringLiteral("/"), Qt::SkipEmptyParts);
            insertIntoCategoryTree(list, pathTokens, m);
        }
    }
    return list;
}

auto TimelineController::getAvailableObjects() -> QVariantList {
    QVariantList list;
    const auto effects = zexium::Core::EffectRegistry::instance().getAllEffects();
    QHash<QString, zexium::Core::EffectMetadata> objectsById;
    for (const auto &meta : effects) {
        if (meta.kind != "object") {
            continue;
        }
        objectsById.insert(meta.id, meta);
    }

    auto translatedCategory = [](const char *source) { return QCoreApplication::translate("zexium::Core::EffectRegistry", source); };

    auto makeItem = [&objectsById](const QString &id) -> QVariantMap {
        QVariantMap item;
        auto it = objectsById.constFind(id);
        if (it == objectsById.cend()) {
            return item;
        }
        item.insert(QStringLiteral("id"), it->id);
        item.insert(QStringLiteral("name"), it->name);
        return item;
    };

    auto appendItem = [&makeItem](QVariantList &target, const QString &id, QSet<QString> &handledIds) {
        QVariantMap item = makeItem(id);
        if (item.isEmpty()) {
            return;
        }
        target.append(item);
        handledIds.insert(id);
    };

    auto appendCategory = [&list, &appendItem](const QString &title, const QStringList &ids, QSet<QString> &handledIds) {
        QVariantList children;
        for (const QString &id : ids) {
            appendItem(children, id, handledIds);
        }
        if (children.isEmpty()) {
            return;
        }
        QVariantMap categoryNode;
        categoryNode.insert(QStringLiteral("isCategory"), true);
        categoryNode.insert(QStringLiteral("title"), title);
        categoryNode.insert(QStringLiteral("children"), children);
        list.append(categoryNode);
    };

    QSet<QString> handledIds;

    appendCategory(translatedCategory("メディア"), {QStringLiteral("video"), QStringLiteral("image"), QStringLiteral("audio")}, handledIds);
    appendItem(list, QStringLiteral("text"), handledIds);
    appendItem(list, QStringLiteral("rect"), handledIds);
    appendItem(list, QStringLiteral("frame_buffer"), handledIds);
    appendItem(list, QStringLiteral("scene"), handledIds);
    appendCategory(translatedCategory("制御"), {QStringLiteral("GroupControl"), QStringLiteral("camera_control")}, handledIds);
    appendCategory(translatedCategory("カスタムオブジェクト"),
                   {QStringLiteral("radial_lines"), QStringLiteral("counter"), QStringLiteral("lens_flare_object"), QStringLiteral("star"), QStringLiteral("snow"), QStringLiteral("rain"), QStringLiteral("track_line"), QStringLiteral("pie_shape"),
                    QStringLiteral("polygon_shape"), QStringLiteral("flare")},
                   handledIds);

    for (const auto &meta : effects) {
        if (meta.kind != "object" || handledIds.contains(meta.id)) {
            continue;
        }
        QVariantMap m;
        m.insert(QStringLiteral("id"), meta.id);
        m.insert(QStringLiteral("name"), meta.name);

        for (const QString &categoryPath : meta.categories) {
            QStringList pathTokens = categoryPath.split(QStringLiteral("/"), Qt::SkipEmptyParts);
            insertIntoCategoryTree(list, pathTokens, m);
        }
    }
    return list;
}

auto TimelineController::getClipTypeColor(const QString &type) -> QString { return zexium::Core::EffectRegistry::instance().getEffect(type).color; }

auto TimelineController::getAvailableAudioPlugins() -> QVariantList { return zexium::Engine::Plugin::AudioPluginManager::instance().getPluginList(); }

auto TimelineController::getPluginCategories() -> QVariantList { return zexium::Engine::Plugin::AudioPluginManager::instance().getCategories(); }

auto TimelineController::getPluginsByCategory(const QString &category) -> QVariantList { return zexium::Engine::Plugin::AudioPluginManager::instance().getPluginsInCategory(category); }

} // namespace zexium::UI
