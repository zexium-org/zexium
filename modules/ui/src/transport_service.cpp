#include <zexium/ui/transport_service.hpp>
#include <QElapsedTimer>

namespace zexium::UI {

TransportService::TransportService(QObject *parent) : QObject(parent), m_timer(new QTimer(this)) {
    m_clock.start();

    m_timer->setTimerType(Qt::PreciseTimer);
    m_timer->setInterval(4);

    connect(m_timer, &QTimer::timeout, this, &TransportService::onTick);
}

auto TransportService::currentFrame() const -> int { return m_currentFrame; }
auto TransportService::isPlaying() const -> bool { return m_isPlaying; }

void TransportService::setCurrentFrame(int f) {
    if (m_currentFrame == f) {
        return;
    }
    m_currentFrame = f;
    emit currentFrameChanged();
}

void TransportService::togglePlay() {
    if (m_isPlaying) {
        m_timer->stop();
        m_isPlaying = false;
    } else {
        m_prePlayFrame = m_currentFrame;
        m_playStartFrame = m_currentFrame;
        m_playStartTime = m_clock.nsecsElapsed();
        m_isPlaying = true;
        m_timer->start();
    }
    emit isPlayingChanged();
}

void TransportService::setCurrentFrame_seek(int f) {
    m_playStartFrame = f;
    m_playStartTime = m_clock.nsecsElapsed();
    setCurrentFrame(f);
}

void TransportService::onTick() {
    if (!m_isPlaying || m_fps <= 0) {
        return;
    }

    qint64 elapsedNs = m_clock.nsecsElapsed() - m_playStartTime;
    double elapsedSec = static_cast<double>(elapsedNs) / 1'000'000'000.0;

    int targetFrame = m_playStartFrame + static_cast<int>(elapsedSec * m_fps * m_playbackSpeed);

    // フレームが変化した場合のみシグナルを発火（無駄な再描画を抑制）
    if (targetFrame != m_currentFrame) {
        setCurrentFrame(targetFrame);
    }
}

void TransportService::updateTimerInterval(double fps) { setFps(fps); }

} // namespace zexium::UI
