#pragma once
#include <memory>
#include <vector>
#include <zexium/engine/plugin/audio_plugin_host.hpp>
#include <zexium/legacy/settings_manager.hpp>

namespace zexium::Engine::Plugin {

class AudioPluginChain {
  public:
    AudioPluginChain() {
        const auto &sm = zexium::Core::SettingsManager::instance();
        m_sampleRate = sm.value(QStringLiteral("defaultProjectSampleRate"), 48000).toDouble();
        m_maxBlockSize = sm.value(QStringLiteral("audioPluginMaxBlockSize"), 4096).toInt();
    }

    void add(std::unique_ptr<IAudioPlugin> plugin);
    void remove(int index);
    void clear();

    void prepare(double sampleRate, int maxBlockSize);
    void process(float *buf, int frameCount);

    int count() const;
    IAudioPlugin *get(int index) const;

  private:
    std::vector<std::unique_ptr<IAudioPlugin>> m_plugins;
    double m_sampleRate = 48000.0;
    int m_maxBlockSize = 4096;
};

} // namespace zexium::Engine::Plugin
