#pragma once
#include <zexium/features/settings/action.hpp>
#include <zexium/features/settings/state.hpp>
#include <zexium/tca/observation.hpp>
#include <zexium/tca/scoped_store.hpp>

namespace zexium::UI {

/// Store の設定を旧 SettingsManager（読み取りミラー）へ複製し、旧経路の書き込みを Store へ転送する橋渡し。
/// 旧 C++ 呼び出し側と QML が移行を終えるまでの一時クラス（PLAN §17）。最後の読み取り側の移行時に本クラスと SettingsManager を削除する。
/// 構築時に現在値を複製し、以降は値の変化ごとに複製する。構築後の setValue は Store の ValueChanged として処理される。
/// store が指す Store より先に破棄する。メインスレッド専用。
class LegacySettingsSync {
  public:
    using SettingsStore = Tca::ScopedStore<Features::Settings::State, Features::Settings::Action>;

    explicit LegacySettingsSync(SettingsStore store);
    ~LegacySettingsSync();
    LegacySettingsSync(const LegacySettingsSync &) = delete;
    auto operator=(const LegacySettingsSync &) -> LegacySettingsSync & = delete;
    LegacySettingsSync(LegacySettingsSync &&) = delete;
    auto operator=(LegacySettingsSync &&) -> LegacySettingsSync & = delete;

  private:
    Tca::Subscription m_subscription;
};

} // namespace zexium::UI
