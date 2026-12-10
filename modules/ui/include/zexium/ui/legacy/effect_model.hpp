#pragma once
#include <QColor>
#include <QHash>
#include <QObject>
#include <QQmlEngine>
#include <QVariant>
#include <QVariantList>
#include <algorithm>
#include <string>
#include <string_view>
#include <vector>
#include <zexium/core/interpolation.hpp>
#include <zexium/script/lua_host.hpp>

namespace zexium::UI {

class EffectModel : public QObject {
    Q_OBJECT

  private:
    static bool isStructuredTrack(const QVariant &raw) {
        const QVariantMap m = raw.toMap();
        return m.contains(QStringLiteral("start")) && m.contains(QStringLiteral("points"));
    }
    static QVariantMap makePoint(int frame, const QVariant &value, const QString &interp = QStringLiteral("none")) {
        QVariantMap p;
        p[QStringLiteral("frame")] = frame;
        p[QStringLiteral("value")] = value;
        p[QStringLiteral("interp")] = interp;
        return p;
    }

    static QVariantList sortPoints(QVariantList points) {
        std::sort(points.begin(), points.end(), [](const QVariant &a, const QVariant &b) { return a.toMap().value(QStringLiteral("frame")).toInt() < b.toMap().value(QStringLiteral("frame")).toInt(); });
        return points;
    }

    static int inferredDurationForTrack(const QVariant &raw) {
        if (isStructuredTrack(raw)) {
            const QVariantList points = raw.toMap().value(QStringLiteral("points")).toList();
            int maxFrame = 0;
            for (const auto &v : std::as_const(points))
                maxFrame = std::max(maxFrame, v.toMap().value(QStringLiteral("frame")).toInt());
            return std::max(1, maxFrame + 1);
        }
        const QVariantList list = raw.toList();
        if (list.isEmpty())
            return 1;
        int maxFrame = 0;
        for (const auto &v : std::as_const(list))
            maxFrame = std::max(maxFrame, v.toMap().value(QStringLiteral("frame")).toInt());
        return std::max(1, maxFrame + 1);
    }

    static QVariantList flattenStructuredTrack(const QVariantMap &track) {
        QVariantList out;
        out.append(track.value(QStringLiteral("start")));
        QVariantList points = track.value(QStringLiteral("points")).toList();
        points = sortPoints(points);
        for (const auto &v : std::as_const(points))
            out.append(v);
        return out;
    }

    /// type（永続化名）のイージングを適用する。未知の名前は線形。
    static double easedProgress(const QString &type, double t, const std::vector<double> &bezier, const QVariantMap &modeParams) {
        const auto kind = zexium::Core::parseInterpolation(type.toStdString()).value_or(zexium::Core::Interpolation::linear);
        const zexium::Core::EasingShape shape{.amplitude = modeParams.value(QStringLiteral("amplitude"), 1.0).toDouble(), .period = modeParams.value(QStringLiteral("period"), 0.3).toDouble()};
        return zexium::Core::evaluateEasing(kind, t, shape, bezier);
    }

    static QVariant evaluateTrack(const QVariantList &track, int frame, const QVariant &fallback) {
        if (track.isEmpty())
            return fallback;
        auto getFrame = [](const QVariant &v) { return v.toMap().value(QStringLiteral("frame")).toInt(); };
        auto getValue = [](const QVariant &v) { return v.toMap().value(QStringLiteral("value")); };
        auto getInterp = [](const QVariant &v) { return v.toMap().value(QStringLiteral("interp")).toString(); };
        auto getModeParams = [](const QVariant &v) { return v.toMap().value(QStringLiteral("modeParams")).toMap(); };
        auto getBezierParams = [](const QVariant &v) -> std::vector<double> {
            const auto map = v.toMap();
            auto it = map.find(QStringLiteral("points"));
            if (it != map.end()) {
                QVariantList lst = it.value().toList();
                std::vector<double> pts;
                for (const auto &val : std::as_const(lst))
                    pts.push_back(val.toDouble());
                return pts;
            }
            return {map.value(QStringLiteral("bzx1"), 0.33).toDouble(), map.value(QStringLiteral("bzy1"), 0.0).toDouble(), map.value(QStringLiteral("bzx2"), 0.66).toDouble(), map.value(QStringLiteral("bzy2"), 1.0).toDouble(), 1.0, 1.0};
        };

        if (frame <= getFrame(track.front()))
            return getValue(track.front());
        if (frame >= getFrame(track.back()))
            return getValue(track.back());

        const bool numeric = fallback.canConvert<double>();
        for (int i = 0; i < track.size() - 1; ++i) {
            const int f0 = getFrame(track[i]), f1 = getFrame(track[i + 1]);
            if (frame < f0 || frame > f1)
                continue;
            const QVariant v0 = getValue(track[i]), v1 = getValue(track[i + 1]);
            const double tRaw = (frame - f0) / double(f1 - f0);
            const QString type = getInterp(track[i]);
            const QVariantMap modeParams = getModeParams(track[i]);

            if (type == QStringLiteral("none"))
                return (frame < f1) ? v0 : v1;
            if (v0.typeId() == QMetaType::QString && v1.typeId() == QMetaType::QString) {
                QColor c0(v0.toString()), c1(v1.typeId() == QMetaType::QString ? v1.toString() : v0.toString());
                if (c0.isValid() && c1.isValid()) {
                    std::vector<double> params;
                    if (type == QStringLiteral("custom"))
                        params = getBezierParams(track[i]);
                    const double t = easedProgress(type, tRaw, params, modeParams);
                    return QColor(static_cast<int>(c0.red() + (c1.red() - c0.red()) * t), static_cast<int>(c0.green() + (c1.green() - c0.green()) * t), static_cast<int>(c0.blue() + (c1.blue() - c0.blue()) * t),
                                  static_cast<int>(c0.alpha() + (c1.alpha() - c0.alpha()) * t))
                        .name(QColor::HexArgb);
                }
            }
            if (!numeric || !v0.canConvert<double>() || !v1.canConvert<double>())
                return v0;
            const double a = v0.toDouble(), b = v1.toDouble();
            if (type == QStringLiteral("random")) {
                const int stepFrames = std::max(1, modeParams.value(QStringLiteral("stepFrames"), 1).toInt()), stepIndex = (frame - f0) / stepFrames;
                const quint32 seed = qHash(f0) ^ qHash(f1) ^ qHash(stepIndex) ^ qHash(static_cast<qint64>(a * 1000)) ^ qHash(static_cast<qint64>(b * 1000));
                return std::min(a, b) + (std::max(a, b) - std::min(a, b)) * (double(seed % 1000000u) / 999999.0);
            }
            if (type == QStringLiteral("alternate")) {
                const int stepFrames = std::max(1, modeParams.value(QStringLiteral("stepFrames"), 1).toInt());
                return ((frame - f0) / stepFrames % 2 == 0) ? a : b;
            }
            std::vector<double> params;
            if (type == QStringLiteral("custom"))
                params = getBezierParams(track[i]);
            return a + (b - a) * easedProgress(type, tRaw, params, modeParams);
        }
        return getValue(track.back());
    }

    static QVariantMap normalizeTrackForDuration(const QVariant &rawTrack, const QVariant &fallback, int durationFrames) {
        if (isStructuredTrack(rawTrack)) {
            QVariantMap raw = rawTrack.toMap();
            QVariantMap start = raw.value(QStringLiteral("start")).toMap();
            QVariantList points = raw.value(QStringLiteral("points")).toList(), nextPoints;
            start[QStringLiteral("frame")] = 0;
            if (!start.contains(QStringLiteral("value")))
                start[QStringLiteral("value")] = fallback;

            const int ceiling = durationFrames;

            for (const auto &v : std::as_const(points)) {
                const int f = v.toMap().value(QStringLiteral("frame")).toInt();
                if (f > 0 && f <= ceiling)
                    nextPoints.append(v);
            }
            QVariantMap out;
            out[QStringLiteral("start")] = start;
            out[QStringLiteral("points")] = sortPoints(nextPoints);
            return out;
        }
        QVariantList legacy = sortPoints(rawTrack.toList()), points;
        QVariantMap start = makePoint(0, legacy.isEmpty() ? fallback : evaluateTrack(legacy, 0, fallback), QStringLiteral("linear"));
        for (const auto &v : std::as_const(legacy)) {
            const int f = v.toMap().value(QStringLiteral("frame")).toInt();
            if (f > 0 && f < durationFrames)
                points.append(v);
        }
        QVariantMap out;
        out[QStringLiteral("start")] = start;
        out[QStringLiteral("points")] = sortPoints(points);
        return out;
    }

  public:
    Q_PROPERTY(QString id READ id CONSTANT)
    Q_PROPERTY(QString name READ name CONSTANT)
    Q_PROPERTY(QString kind READ kind CONSTANT)
    Q_PROPERTY(QStringList categories READ categories CONSTANT)
    Q_PROPERTY(bool enabled READ isEnabled WRITE setEnabled NOTIFY enabledChanged)
    Q_PROPERTY(QVariantMap params READ params NOTIFY paramsChanged)
    Q_PROPERTY(QString qmlSource READ qmlSource CONSTANT)
    Q_PROPERTY(QVariantMap keyframeTracks READ keyframeTracks NOTIFY keyframeTracksChanged)
    Q_PROPERTY(QVariantMap uiDefinition READ uiDefinition CONSTANT)

    explicit EffectModel(const QString &id, const QString &name, const QString &kind, const QStringList &categories, const QVariantMap &params = {}, const QString &qmlSource = "", const QVariantMap &uiDef = {}, QObject *parent = nullptr)
        : QObject(parent), m_id(id), m_name(name), m_kind(kind), m_categories(categories), m_enabled(true), m_params(params), m_qmlSource(qmlSource), m_uiDefinition(uiDef) {
        for (auto it = m_params.begin(); it != m_params.end(); ++it) {
            QVariantMap track;
            QVariantMap start;
            start[QStringLiteral("frame")] = 0;
            start[QStringLiteral("value")] = it.value();
            start[QStringLiteral("interp")] = QStringLiteral("none");
            track[QStringLiteral("start")] = start;
            track[QStringLiteral("points")] = QVariantList();
            m_keyframeTracks[it.key()] = track;
        }
    }

    QString id() const { return m_id; }
    QString name() const { return m_name; }
    QString kind() const { return m_kind; }
    QStringList categories() const { return m_categories; }
    bool isEnabled() const { return m_enabled; }
    QVariantMap params() const { return m_params; }
    QString qmlSource() const { return m_qmlSource; }
    QVariantMap keyframeTracks() const { return m_keyframeTracks; }
    QVariantMap uiDefinition() const { return m_uiDefinition; }

    EffectModel *clone() const {
        auto *copy = new EffectModel(m_id, m_name, m_kind, m_categories, m_params, m_qmlSource, m_uiDefinition);
        copy->m_enabled = m_enabled;
        copy->m_keyframeTracks = m_keyframeTracks;
        copy->m_lastDuration = m_lastDuration;
        return copy;
    }

    Q_INVOKABLE QVariantList keyframeListForUi(const QString &paramName) const {
        const QVariant raw = m_keyframeTracks.value(paramName);
        if (isStructuredTrack(raw))
            return flattenStructuredTrack(raw.toMap());
        QVariantList list = raw.toList();
        std::sort(list.begin(), list.end(), [](const QVariant &a, const QVariant &b) { return a.toMap().value(QStringLiteral("frame")).toInt() < b.toMap().value(QStringLiteral("frame")).toInt(); });
        return list;
    }

    Q_INVOKABLE bool isEndpointFrame(const QString &paramName, int frame) const {
        const QVariant raw = m_keyframeTracks.value(paramName);
        const int startFrame = isStructuredTrack(raw) ? raw.toMap().value(QStringLiteral("start")).toMap().value(QStringLiteral("frame")).toInt() : 0;
        return frame == startFrame;
    }

    Q_INVOKABLE void syncTrackEndpoints(int durationFrames) {
        m_resolvedCache.clear();
        const int oldDuration = m_lastDuration;
        m_lastDuration = durationFrames;
        for (auto it = m_params.begin(); it != m_params.end(); ++it) {
            const QString &key = it.key();
            auto ktIt = m_keyframeTracks.find(key);
            if (ktIt == m_keyframeTracks.end() || !isStructuredTrack(ktIt.value())) {
                QVariantMap start;
                start[QStringLiteral("frame")] = 0;
                start[QStringLiteral("value")] = it.value();
                start[QStringLiteral("interp")] = QStringLiteral("none");
                QVariantMap track;
                track[QStringLiteral("start")] = start;
                track[QStringLiteral("points")] = QVariantList();
                m_keyframeTracks[key] = track;
            } else if (oldDuration > 0 && oldDuration != durationFrames) {
                QVariantMap track = ktIt.value().toMap();
                QVariantList points = track[QStringLiteral("points")].toList();
                bool changed = false;
                for (int i = 0; i < points.size(); ++i) {
                    QVariantMap kf = points[i].toMap();
                    if (kf[QStringLiteral("frame")].toInt() == oldDuration) {
                        kf[QStringLiteral("frame")] = durationFrames;
                        points[i] = kf;
                        changed = true;
                        break;
                    }
                }
                if (changed) {
                    track[QStringLiteral("points")] = sortPoints(points);
                    m_keyframeTracks[key] = track;
                }
            }
        }
        emit keyframeTracksChanged();
    }

    Q_INVOKABLE QVariantMap splitTracks(int firstHalfDuration, int originalDuration) {
        m_resolvedCache.clear();
        QVariantMap secondHalfTracks;
        if (originalDuration < 1)
            return secondHalfTracks;

        const int firstEndFrame = std::max(0, firstHalfDuration - 1);
        const int secondHalfDur = std::max(1, originalDuration - firstHalfDuration);
        const int secondEndFrame = std::max(0, secondHalfDur - 1);
        QVariantMap currentTracks = m_keyframeTracks;

        for (auto it = m_params.begin(); it != m_params.end(); ++it) {
            const QString key = it.key();
            const QVariant fallback = it.value();
            QVariantMap track = normalizeTrackForDuration(currentTracks.value(key), fallback, originalDuration);
            QVariantList flat = flattenStructuredTrack(track);
            QVariantMap start = track.value(QStringLiteral("start")).toMap();
            QVariantList points = track.value(QStringLiteral("points")).toList();
            QVariantMap firstTrack;
            QVariantList firstPoints;
            for (const auto &v : std::as_const(points)) {
                const int f = v.toMap().value(QStringLiteral("frame")).toInt();
                if (f > 0 && f < firstEndFrame)
                    firstPoints.append(v.toMap());
            }
            firstTrack[QStringLiteral("start")] = start;
            firstTrack[QStringLiteral("points")] = firstPoints;
            currentTracks[key] = firstTrack;

            QVariantMap secondTrack;
            QVariantMap secondStart;
            secondStart[QStringLiteral("frame")] = 0;
            secondStart[QStringLiteral("value")] = evaluateTrack(flat, firstHalfDuration, fallback);
            secondStart[QStringLiteral("interp")] = start.value(QStringLiteral("interp"), QStringLiteral("none"));
            QVariantList secondPoints;
            for (const auto &v : std::as_const(points)) {
                auto m = v.toMap();
                const int f = m.value(QStringLiteral("frame")).toInt();
                if (f > firstHalfDuration && f < std::max(0, originalDuration - 1)) {
                    m[QStringLiteral("frame")] = f - firstHalfDuration;
                    const int nf = m.value(QStringLiteral("frame")).toInt();
                    if (nf > 0 && nf < secondEndFrame)
                        secondPoints.append(m);
                }
            }
            secondTrack[QStringLiteral("start")] = secondStart;
            secondTrack[QStringLiteral("points")] = secondPoints;
            secondHalfTracks[key] = secondTrack;
        }
        m_keyframeTracks = currentTracks;
        emit keyframeTracksChanged();
        return secondHalfTracks;
    }

    Q_INVOKABLE QStringList availableEasings() const {
        QStringList names;
        for (const auto kind : zexium::Core::allInterpolations()) {
            const std::string_view name = zexium::Core::interpolationName(kind);
            names << QString::fromUtf8(name.data(), static_cast<qsizetype>(name.size()));
        }
        return names;
    }

    void setEnabled(bool e) {
        m_resolvedCache.clear();
        if (m_enabled != e) {
            m_enabled = e;
            emit enabledChanged();
        }
    }

    Q_INVOKABLE void setParam(const QString &key, const QVariant &val) {
        invalidateCache(key);
        if (m_params[key] != val) {
            m_params[key] = val;

            auto ktIt = m_keyframeTracks.find(key);
            if (ktIt != m_keyframeTracks.end()) {
                QVariant trackVar = ktIt.value();
                if (isStructuredTrack(trackVar)) {
                    QVariantMap trackMap = trackVar.toMap();
                    QVariantMap startPoint = trackMap.value(QStringLiteral("start")).toMap();
                    if (startPoint.value(QStringLiteral("frame")).toInt() == 0) {
                        startPoint[QStringLiteral("value")] = val;
                        trackMap[QStringLiteral("start")] = startPoint;
                        m_keyframeTracks[key] = trackMap;
                        emit keyframeTracksChanged();
                    }
                }
            }

            emit paramsChanged();
            emit paramChanged(key, val);
        }
    }

    Q_INVOKABLE void setKeyframe(const QString &paramName, int frame, const QVariant &value, const QVariantMap &options) {
        invalidateCache(paramName);
        const QVariant fallback = m_params.value(paramName);
        QVariantMap track = normalizeTrackForDuration(m_keyframeTracks.value(paramName), fallback, inferredDurationForTrack(m_keyframeTracks.value(paramName)));

        QVariantMap start = track.value(QStringLiteral("start")).toMap();
        QVariantList points = track.value(QStringLiteral("points")).toList();
        const QString interp = options.value(QStringLiteral("interp"), QStringLiteral("none")).toString();

        const int startFrame = start.value(QStringLiteral("frame")).toInt();

        if (frame <= startFrame) {
            start[QStringLiteral("value")] = value;
            start[QStringLiteral("interp")] = options.value(QStringLiteral("interp"), start.value(QStringLiteral("interp"), QStringLiteral("none")));

            m_params[paramName] = value;

            track[QStringLiteral("start")] = start;
            m_keyframeTracks[paramName] = track;
            emit keyframeTracksChanged();
            return;
        }

        QVariantMap kf;
        kf[QStringLiteral("frame")] = frame;
        kf[QStringLiteral("value")] = value;
        kf[QStringLiteral("interp")] = interp;
        auto it = options.find(QStringLiteral("points"));
        if (it != options.end())
            kf[QStringLiteral("points")] = it.value();
        it = options.find(QStringLiteral("modeParams"));
        if (it != options.end())
            kf[QStringLiteral("modeParams")] = it.value();

        bool updated = false;
        for (int i = 0; i < points.size(); ++i) {
            if (points[i].toMap().value(QStringLiteral("frame")).toInt() == frame) {
                points[i] = kf;
                updated = true;
                break;
            }
        }
        if (!updated)
            points.append(kf);

        track[QStringLiteral("points")] = sortPoints(points);
        m_keyframeTracks[paramName] = track;
        emit keyframeTracksChanged();
    }

    Q_INVOKABLE void removeKeyframe(const QString &paramName, int frame) {
        invalidateCache(paramName);
        const QVariant fallback = m_params.value(paramName);
        QVariantMap track = normalizeTrackForDuration(m_keyframeTracks.value(paramName), fallback, inferredDurationForTrack(m_keyframeTracks.value(paramName)));

        const int startFrame = track.value(QStringLiteral("start")).toMap().value(QStringLiteral("frame")).toInt();
        if (frame <= startFrame)
            return;
        QVariantList points = track.value(QStringLiteral("points")).toList(), next;
        for (const auto &v : std::as_const(points))
            if (v.toMap().value(QStringLiteral("frame")).toInt() != frame)
                next.append(v);
        track[QStringLiteral("points")] = next;
        m_keyframeTracks[paramName] = track;
        emit keyframeTracksChanged();
    }

    Q_INVOKABLE bool moveKeyframe(const QString &paramName, int oldFrame, int newFrame) {
        if (oldFrame == newFrame)
            return true;

        invalidateCache(paramName);
        const QVariant fallback = m_params.value(paramName);
        QVariantMap track = normalizeTrackForDuration(m_keyframeTracks.value(paramName), fallback, inferredDurationForTrack(m_keyframeTracks.value(paramName)));

        const int startFrame = track.value(QStringLiteral("start")).toMap().value(QStringLiteral("frame")).toInt();
        if (oldFrame <= startFrame || newFrame <= startFrame)
            return false;

        QVariantList points = track.value(QStringLiteral("points")).toList();
        int sourceIndex = -1;
        for (int i = 0; i < points.size(); ++i) {
            const int frame = points[i].toMap().value(QStringLiteral("frame")).toInt();
            if (frame == newFrame)
                return false;
            if (frame == oldFrame)
                sourceIndex = i;
        }

        if (sourceIndex < 0)
            return false;

        QVariantMap moved = points[sourceIndex].toMap();
        moved[QStringLiteral("frame")] = newFrame;
        points[sourceIndex] = moved;
        track[QStringLiteral("points")] = sortPoints(points);
        m_keyframeTracks[paramName] = track;
        emit keyframeTracksChanged();
        return true;
    }

    Q_INVOKABLE QVariantMap evaluatedParams(int frame, double fps = 60.0) const {
        QVariantMap out;
        for (auto it = m_params.cbegin(); it != m_params.cend(); ++it) {
            out[it.key()] = evaluatedParam(it.key(), frame, fps);
        }
        return out;
    }

    Q_INVOKABLE QVariant evaluatedParam(const QString &paramName, int frame, double fps = 60.0) const {
        const QVariant fallback = m_params.value(paramName);
        auto ktIt = m_keyframeTracks.find(paramName);
        if (ktIt == m_keyframeTracks.end())
            return fallback;

        auto rcIt = m_resolvedCache.find(paramName);
        if (rcIt == m_resolvedCache.end()) {
            const QVariant raw = ktIt.value();
            if (isStructuredTrack(raw)) {
                int d = (m_lastDuration > 0) ? m_lastDuration : inferredDurationForTrack(raw);
                QVariantMap normalized = normalizeTrackForDuration(raw, fallback, d);
                rcIt = m_resolvedCache.insert(paramName, flattenStructuredTrack(normalized));
            } else {
                rcIt = m_resolvedCache.insert(paramName, sortPoints(raw.toList()));
            }
        }
        QVariant baseValue = evaluateTrack(rcIt.value(), frame, fallback);

        QString strVal = m_params.value(paramName).toString();
        if (strVal.startsWith(QStringLiteral("="))) {
            std::string expr = strVal.mid(1).toStdString();
            double time = (fps > 0.0) ? frame / fps : 0.0;
            return zexium::Scripting::LuaHost::instance().evaluate(expr, time, 0, baseValue.toDouble());
        }

        return baseValue;
    }

    void setKeyframeTracks(const QVariantMap &tracks) {
        m_keyframeTracks = tracks;
        emit keyframeTracksChanged();
    }

    void invalidateCache(const QString &paramName) const {
        if (!paramName.isEmpty()) {
            m_resolvedCache.remove(paramName);
        }
    }

  signals:
    void enabledChanged();
    void paramsChanged();
    void paramChanged(const QString &key, const QVariant &val);
    void keyframeTracksChanged();

  private:
    QString m_id;
    QString m_name;
    QString m_kind;
    QStringList m_categories;
    bool m_enabled;
    QVariantMap m_params;
    QString m_qmlSource;
    QVariantMap m_uiDefinition;
    QVariantMap m_keyframeTracks;

    mutable int m_lastDuration = -1;
    mutable QHash<QString, QVariantList> m_resolvedCache;
};
} // namespace zexium::UI
