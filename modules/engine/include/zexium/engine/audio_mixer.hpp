#pragma once
#include <zexium/engine/plugin/audio_plugin_chain.hpp>
#include <QAudioFormat>
#include <QAudioSink>
#include <QHash>
#include <QIODevice>
#include <QObject>
#include <QPointer>
#include <memory>
#include <unordered_map>

namespace zexium::Core {
class AudioDecoder;
}

namespace zexium::Engine {

class AudioMixer : public QObject {
    Q_OBJECT
  public:
    explicit AudioMixer(QObject *parent = nullptr);
    ~AudioMixer();

    void registerDecoder(int clipId, zexium::Core::AudioDecoder *decoder);
    void unregisterDecoder(int clipId);

    bool isReady() const;

    void processFrame(int currentFrame, double fps, int samplesPerFrame);
    void reset();

    std::vector<float> mix(int currentFrame, double fps, int samplesPerFrame);

    Plugin::AudioPluginChain &getChain(int clipId);
    void clearChain(int clipId);

    void setPlaybackSpeed(double speed) { m_playbackSpeed = speed; }
    void setSampleRate(int sampleRate);

  private:
    std::unique_ptr<QAudioSink> m_audioSink;
    QIODevice *m_audioOutput = nullptr;
    QAudioFormat m_format;
    std::unordered_map<int, zexium::Core::AudioDecoder *> m_decoders;
    QHash<int, std::shared_ptr<Plugin::AudioPluginChain>> m_chains;
    int m_lastFrame = -1;
    double m_playbackSpeed = 1.0;
    QHash<int, double> m_clipPhase;
    QHash<int, int> m_clipLastFrame;

    std::vector<float> m_masterBuffer;
    std::vector<float> m_clipSamples;
    int m_lastSamplesPerFrame = 0;
};

} // namespace zexium::Engine
