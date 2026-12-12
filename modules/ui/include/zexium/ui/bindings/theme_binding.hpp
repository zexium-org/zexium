#pragma once
#include <zexium/features/settings/action.hpp>
#include <zexium/features/settings/state.hpp>
#include <zexium/tca/observation.hpp>
#include <zexium/tca/scoped_store.hpp>

namespace zexium::UI {

/// 設定から導出したテーマ（Features::Settings::theme）を、アプリケーションの配色へ反映する View 側の束縛。旧 ThemeController の置換。
/// 構築時に現在のテーマを反映し、以降はテーマが変わるたびに反映する。QGuiApplication の生成後に構築し、store が指す Store より先に破棄する。
class ThemeBinding {
  public:
    using SettingsStore = Tca::ScopedStore<Features::Settings::State, Features::Settings::Action>;

    explicit ThemeBinding(const SettingsStore &store);
    ~ThemeBinding() = default;
    ThemeBinding(const ThemeBinding &) = delete;
    auto operator=(const ThemeBinding &) -> ThemeBinding & = delete;
    ThemeBinding(ThemeBinding &&) = delete;
    auto operator=(ThemeBinding &&) -> ThemeBinding & = delete;

  private:
    Tca::Subscription m_subscription;
};

} // namespace zexium::UI
