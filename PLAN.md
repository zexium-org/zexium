# PLAN: モジュール化と TCA 全面採用

対象: zexium
前提: C++26、Qt6、QML、CMake 4.0
方針: 依存方向をディレクトリで固定し、GUI を The Composable Architecture（TCA）で統一する。

---

## 1. 現状の違反（事実）

| # | 事実 | 影響 |
|---|---|---|
| V1 | `zexium_Core` が Qt Core/Gui/Widgets/Concurrent/Network/Multimedia/Qml にリンク | core が Qt 非依存でない |
| V2 | `core/effect_model.hpp` が `scripting/lua_host.hpp` を include | core→scripting の逆流 |
| V3 | `scripting/mod_engine.cpp` が `ui/timeline_controller.hpp` を include。ui→scripting と循環 | 循環依存 |
| V4 | `core/project_serializer.cpp` が `ui/project_service.hpp`、`ui/timeline_service.hpp` を include | core→ui の逆流 |
| V5 | `engine/ecs_system.cpp` が `ui/bridge/core_bridge.hpp`（QObject）を include | engine→ui の逆流 |
| V6 | ドメイン型（`ClipData`、`SceneData`、`EffectModel`）が `zexium::UI` 名前空間かつ `ui/include` にある | 層と名前空間の不一致 |
| V7 | `ClipData` が `QList<EffectModel*>`（QObject の生ポインタ）を保持 | 所有権不明。ドメインが QObject に固定 |
| V8 | CMake が「UI依存ファイル」を `list(REMOVE_ITEM)` で core から ui へ付け替え | ディレクトリと責務の不一致 |
| V9 | `effect_model.hpp` は 721 行のヘッダオンリー。QObject、QVariant、イージング表、ベジェ解法、Lua 呼び出しが混在 | 責務過多 |
| V10 | `core/src/main.cpp` が全層を include | エントリポイントが core にある |
| V11 | 全モジュールが `file(GLOB)` 収集。`include/` 直下がフラット | 公開と非公開の区別なし |
| V12 | `add_subdirectory(tests)` が無条件。`Qt6::Test` が find_package 必須 | テストが本番ビルドに混入（2-03 違反） |
| V13 | 警告抑制フラグ 4 種（`-Wno-non-virtual-dtor`、`-Wno-deprecated-declarations`、`-Wno-nullability-extension`、`-Wno-unused-parameter`） | 2-10 違反 |
| V14 | シングルトン `CoreBridge::instance()`、`LuaHost::instance()`、`Core::Context::instance()` | 隠れ依存 |

行数超過:

| 種別 | ファイル（行数） |
|---|---|
| cpp | `audio_plugin_manager.cpp`（805）、`video_encoder.cpp`（745）、`package_manager.cpp`（667）、`video_decoder.cpp`（632）、`timeline_clip.cpp`（954）、`timeline_controller_clip.cpp`（752） |
| QML | `SettingDialog`（1479）、`MainWindow`（1379）、`EasingConfigWindow`（1227）、`TimelineView`（944） |

---

## 2. 調査結果

### 2.1 TCA の構成要素

- 機能を State、Action、Reducer、Effect、Store で定義する。
- Reducer は「現在の状態と Action から次の状態を導く関数」で、実行すべき Effect も返す。
- Store は機能を駆動するランタイム。全 Action を Store に送り、状態変化を観測して UI を更新する。
- 依存（API クライアント等）は Reducer へ注入する。Effect の実体が無くても機能全体を実装できる。
- 現行版の Reducer は `@Reducer` マクロで宣言する。
- 共有状態は `Shared` で扱う。非同期コンテキスト用に `Shared.withLock` が追加されている。
- 取得できた最新リリース情報は 1.11 系。以降の版は未確認。

### 2.2 C++ での実装手段（lager）

- lager は値指向設計と単方向データフローを実現する「C++ 版 Redux」。Qt 向けイベントループ（`event_loop/qt.hpp`、`event_loop/qml.hpp`）を持つ。
- Effect はコンテキストを受け取る手続き。コンテキスト経由で Action を配送し、依存性注入でサービスを取得する。
- Reducer は `pair<Model, effect>` を返せる。Store が Effect を検出して実行する。依存は `with_deps` で渡す。
- モジュール合成は `std::visit` による手動合成。
- 調査範囲のドキュメントでは、Effect のキャンセル ID、Scope/ifLet/forEach 相当の合成子、Presents 相当のナビゲーション、網羅的 TestStore は確認できなかった。

### 2.3 判断

- lager は思想が TCA に最も近く、設計の参照元とする。
- TCA 徹底には上記の未確認機能を自前で持つ必要がある。
- 本プロジェクトは C++26。`std::expected`、concepts、`std::variant` を利用できる。
- Boost、immer、zug への依存を避け、Qt 非依存の自前ランタイム `tca` を新設する。lager は参照のみ。

---

## 3. TCA 準拠規約（C++ への写像）

| # | TCA の原則 | 本プロジェクトの規約 | 強制手段 |
|---|---|---|---|
| T1 | State は値型 | `operator==` を `= default` で持つ構造体。ポインタ、QObject、ハンドルを禁止 | concept `StateLike`、リント |
| T2 | Action は閉じた直和型 | `std::variant`。事実を表す命名（`saveButtonTapped`、`clipDragEnded`） | concept `ActionLike` |
| T3 | Reducer は純粋 | 時刻、乱数、I/O、スレッド、ファイル、Qt を禁止 | `features` の Qt リンク禁止、禁止 API の grep |
| T4 | 副作用は Effect のみ | `Effect<Action>` を返す | 型で強制 |
| T5 | 依存は Client（クロージャ構造体） | `struct XClient { std::function<…> … }`。`live`、`test` の値を持つ。virtual 不使用 | `Dependencies` コンテナ |
| T6 | 単一ルート Store とスコープ | `Store<AppFeature>` 1 つ。子は `ScopedStore` | シングルトン禁止 |
| T7 | View は状態を読み Action を送る | QML とファサードにロジックを置かない。変更は `send` のみ | リント、ファサード行数上限 |
| T8 | ナビゲーションは状態 | `std::optional<Destination>`（`std::variant`）、スタック用 `std::vector<Path>` | `WindowHost` が状態を観測して開閉 |
| T9 | 網羅的テスト | 全 Reducer に TestStore テスト。Qt 非依存で実行 | CI |
| T10 | Effect のキャンセル | 機能ごとの `enum class CancelId` | 型で強制 |
| T11 | 状態に巨大データを置かない | デコード済みフレームとテクスチャは `render`、`media` のキャッシュ。状態は強い型 ID のみ | レビュー規約 |
| T12 | ジェスチャは一時状態と確定を分離 | ドラッグ中は `DragState` を更新。`dragEnded` で Document へ確定し Undo を 1 回にする | 規約 |

---

## 4. アーキテクチャ

### 4.1 層と依存方向

```
                 apps/zexium                  ← 合成ルート（Store 生成、live 依存の注入）
                      │
              ┌───────┴────────┐
              ui              live            ← ui: QML、ファサード、WindowHost
              │                │                 live: Client の本番実装
              │          ┌─────┼──────┬───────┐
              │      live/qt  live/media  live/audio  live/script …
              ▼                │
          features ◄── clients ◄── tca          ← features: Reducer 群（Qt 非依存）
              │           │                       clients: Client 型とテスト値
              ▼           ▼
            core ◄── media  audio  script  engine  render   ← 基盤（相互依存禁止）
```

規則:

- R1: 依存は下向きのみ。同層の相互依存は禁止。
- R2: `core`、`tca`、`clients`、`features`、`media`、`audio`、`script`、`engine` は Qt 非依存。
- R3: `features` は `media`、`audio`、`script`、`engine`、`render`、`live` に依存しない。副作用は `clients` 経由のみ。
- R4: Qt 依存は `render`、`live/qt`、`ui` に限る。
- R5: `media`、`audio`、`script` は `tca` と `clients` を知らない。live 層が Client へ包む。
- R6: Store 操作はメインスレッドのみ。Effect はワーカで走り、結果は `Scheduler` Client 経由でメインへ戻る。
- R7: リアルタイム系（オーディオコールバック、レンダスレッド）は Store に触れない。Store が公開する不変スナップショット（`shared_ptr<const T>`）のみ読む。

### 4.2 モジュール責務

| モジュール | 責務 | 依存 |
|---|---|---|
| core | 値型ドメイン（Document、Scene、Clip、EffectInstance、`ParamValue`、Track）、`IdentifiedVector<Id,T>`、イージング、`RenderPlan` 契約、強い型 ID、バージョン | std |
| tca | `Reducer` concept、`Effect`、`Store`、`ScopedStore`、`Dependencies`、合成子（`Scope`、`IfLet`、`ForEach`、`Presents`、`Undoable`）、`TestStore`、`TestScheduler` | std |
| clients | Client 型定義と `test_value`（`MediaClient`、`EncoderClient`、`AudioPluginClient`、`ScriptClient`、`SettingsStorageClient`、`ProjectStorageClient`、`PackageClient`、`PlaybackClock`、`Scheduler`、`FileDialogClient`） | tca、core |
| features | Reducer 群（§6） | tca、clients、core |
| media / audio / script | FFmpeg、DSP と Carla、LuaJIT。TCA を知らない素の API | core |
| engine | スナップショットと時刻から `RenderPlan` を生成する ECS、ベイク | core |
| render | RHI コンポジタ、テクスチャキャッシュ、シェーダ、テキストラスタライザ | core、Qt Gui |
| live | 各 Client の本番実装。`live/media`、`live/audio`、`live/script` は Qt 非依存。`live/qt` は QSettings、Network、ダイアログ、タイマ | clients と各基盤。Qt は `live/qt` のみ |
| ui | `StoreFacade`（QObject）、`ListModelAdapter`、`WindowHost`、QQuickItem、QML | features、tca、render、engine、Qt Quick |
| content | 実行時ロードされる effects、objects、シェーダ、SDK 用 QML ベース | なし（データ） |

### 4.3 ディレクトリ

```
zexium/
├─ CMakeLists.txt            # 設定と add_subdirectory のみ
├─ cmake/            ZexiumModule.cmake  ZexiumQml.cmake  ZexiumShaders.cmake  ZexiumVersion.cmake
├─ modules/
│   ├─ core/      include/zexium/core/  src/  tests/
│   ├─ tca/       include/zexium/tca/   src/  tests/   testing/（TestStore。本番にリンクしない）
│   ├─ clients/   include/zexium/clients/  src/（test 値）  tests/
│   ├─ features/  include/zexium/features/<feature>/{state,action,feature}.hpp  src/<feature>/  tests/
│   ├─ media/  audio/  script/  engine/  render/
│   ├─ live/      media/  audio/  script/  qt/
│   └─ ui/        include/  src/{bindings,windows,items}/  qml/<モジュール別>/
├─ content/        sdk/  effects/  objects/  shaders/
├─ apps/zexium/    main.cpp  composition_root.cpp  resources.qrc  windows/*.rc
├─ i18n/  assets/  tools/  vendor/  repos/
```

公開と非公開の規約:

- 公開ヘッダは `include/zexium/<m>/` のみ。`#include <zexium/core/clip.hpp>` の形で参照する。
- 非公開ヘッダは `src/`。同一モジュール内だけから見える。
- 他モジュールの `src/` への include を禁止。相対 `../../` include を禁止。
- 名前空間はディレクトリと一致（`zexium::tca`、`zexium::features::timeline` 等）。`zexium::UI` に混在するドメイン型は移動する。
- `features/<feature>/` は `state.hpp`、`action.hpp`、`feature.hpp` の 3 点を公開し、実装は `src/` に置く。1 ファイル 400 行以内。超える場合は Reducer をスライスに分ける。

---

## 5. tca ランタイム設計

### 5.1 主要 API（概念図）

```cpp
template <class R> concept Reducer = requires(const R& r, typename R::State& s,
        typename R::Action a, const Dependencies& d) {
    requires std::equality_comparable<typename R::State>;
    { r.reduce(s, std::move(a), d) } -> std::same_as<Effect<typename R::Action>>;
};

struct TransportFeature {
    struct State { bool playing = false; FrameIndex frame{}; bool operator==(const State&) const = default; };
    struct PlayButtonTapped {};
    struct PauseButtonTapped {};
    struct Ticked { FrameIndex frame; };
    using Action = std::variant<PlayButtonTapped, PauseButtonTapped, Ticked>;
    enum class CancelId { playback };

    Effect<Action> reduce(State& s, Action a, const Dependencies& d) const;
};
```

| 要素 | 仕様 |
|---|---|
| `Effect<A>` | `none()`、`run(fn(Send<A>))`、`merge`、`concatenate`、`.cancellable(id, cancel_in_flight)`、`cancel(id)`。`Send<A>` はスレッドセーフで、メインスレッドへ戻して投入する |
| `Dependencies` | 型をキーにした Client コンテナ。`get<MediaClient>()`。生成時に live または test を選択。`with_dependencies` でスコープごとに上書き |
| 合成子 | `Scope(&State::x, &Action::x, R)`、`IfLet`（optional の子）、`ForEach`（`IdentifiedVector` の子）、`Presents`（Destination）、`CombineReducers`、`Reduce(lambda)` |
| `Store<R>` | 状態保持、`send`、Effect 実行。メインスレッド専用。`observe(projector, eq)` で変化通知。`scope(...)` で子 Store |
| `Undoable<R>` | 指定サブ状態のスナップショット履歴を持つ高階 Reducer。`commands.hpp` を置換 |
| `TestStore<R>` | `send(action, expect(State&))`、`receive(action, expect)`。期待外の状態変化、未受信 Action、残存 Effect を失敗にする。`TestScheduler` で時間を制御 |

### 5.2 設計判断

- Reducer は `State&` を直接変更する（TCA の `inout` と同じ）。状態コピーを避ける。
- 大きなコレクション（Clip 群）は `IdentifiedVector<ClipId, Clip>` で持ち、要素ごとのリビジョンを管理する。UI の差分検知を O(変更数) にする。
- 描画とオーディオへの引き渡しは、Store が公開する不変スナップショットで行う。`render` と `audio` は状態を直接読まない。
- コンパイル時間対策として、機能境界で型消去（`AnyReducer`）を使い、各機能は `.cpp` で明示的にインスタンス化する。

---

## 6. 機能ツリーと既存コードの対応

```
AppFeature
├─ launcher           ProjectLauncher
├─ project?           ProjectFeature（IfLet）
│   ├─ document       core::Document + Undoable
│   ├─ timeline       ズーム、スクロール、選択、スナップ、DragState（一時状態）
│   ├─ transport      再生、シーク、ループ
│   ├─ inspector      パラメータとキーフレーム編集、イージング編集
│   ├─ media          アセット、プローブ結果
│   ├─ export         設定、進捗、キャンセル
│   ├─ audio          プラグインチェーン
│   └─ destination?   exportDialog | sceneSettings | projectSettings | easingConfig …
├─ settings           各ページ、テーマ、ショートカット
├─ packages           PackageManager
├─ mods               ModEngine
└─ destination?       about | systemSettings | packageManager
```

| 現行 | 移行先 |
|---|---|
| `ProjectService`、`project_serializer` | `ProjectFeature` + `ProjectStorageClient`（シリアライズは `live/qt`） |
| `TimelineService`、`TimelineController` と 8 つの cpp | `TimelineFeature` を `ClipReducer`、`LayerReducer`、`SceneReducer`、`EffectReducer` に分割 |
| `SelectionService` | `TimelineState::selection` + `SelectionReducer` |
| `TransportService`、`CoreBridge`（シングルトン、SPSC キュー） | `TransportFeature` + `PlaybackClock` Client。キュー廃止。再生は Effect が `Ticked` を送る |
| `TimelineExportManager` | `ExportFeature` + `EncoderClient` |
| `TimelineMediaManager` | `MediaFeature` + `MediaClient` |
| `WindowManager`、`Workspace` | `destination` 状態 + ui の `WindowHost`（状態を観測して開閉） |
| `SettingsManager`、`ThemeController` | `SettingsFeature` + `SettingsStorageClient`。テーマは状態から導出 |
| `PackageManager` | `PackagesFeature` + `PackageClient` |
| `ModEngine`、`LuaHost`（シングルトン） | `ModsFeature` + `ScriptClient`。式評価も `ScriptClient` |
| `commands.hpp` | `Undoable` 高階 Reducer |
| `BakeController` | `BakeClient`（Effect から呼ぶ） |
| `AudioPluginManager`（805 行） | `AudioPluginClient`（`live/audio` で実装）。チェーン構成は状態 |
| `EffectModel`、`DocumentModel`（QObject） | `core::EffectInstance`、`core::Document`（値型）。QObject は廃止 |
| `ecs_system`、`composite_snapshot` | `engine` が `Document` スナップショットから `RenderPlan` を生成 |

---

## 7. 循環依存の解消

| 現状 | 解消 |
|---|---|
| V2: `EffectModel`→`LuaHost` | 式評価を `ScriptClient` に定義。`script` を `live/script` が包み、合成ルートが注入 |
| V3: `ModEngine`→`TimelineController` | `ModsFeature`（features）と `ScriptClient` に分解。`script` は VM ラッパのみ |
| V4: serializer→ui サービス | `core::Document` の入出力のみ。`live/qt` の `ProjectStorageClient` が実装 |
| V5: `ecs_system`→`CoreBridge` | `PlaybackClock` Client と不変スナップショットに置換。`engine` は Qt と Store を知らない |
| V6/V7: `ClipData`、`EffectModel` | `core::Clip` が `std::vector<core::EffectInstance>` を値で保持 |
| V8: CMake の付け替え | ディレクトリ移動で消滅 |
| V14: シングルトン | 合成ルートで生成し、`Dependencies` で注入 |

---

## 8. 巨大ファイルの分割方針

| 現状 | 分割先 |
|---|---|
| `effect_model.hpp`（721） | `core/param_value`、`core/track`（キーフレームと補間）、`core/easing`（イージング表とベジェ）、`core/effect_instance` |
| `timeline_controller` と 8 つの cpp（約 2,400 行） | `features/timeline` のスライス Reducer + ui の薄い `TimelineFacade` 1 つ |
| `timeline_clip.cpp`（954） | 編集、分割、移動、スナップに分け、純ロジックは `core/timeline` へ |
| `audio_plugin_manager.cpp`（805） | `audio`: `scanner`、`instance`、`state_codec`。`live/audio`: Client 実装。`carla_backend` は非公開 |
| `video_encoder.cpp`（745） | `muxer`、`video_stream`、`audio_stream`、`encoder_session` |
| `package_manager.cpp`（667） | `repository_client`、`installer`、`manifest`、`version_resolver`（`live/qt`） |
| `video_decoder.cpp`（632） | `demuxer`、`codec_session`、`seek`、`frame_convert` |
| QML 4 ファイル（計 5,000 行超） | 画面単位でコンポーネント化し、各 300 行以下 |

---

## 9. UI 層（QML）設計

QML は View に相当する。

| 要素 | 仕様 |
|---|---|
| `StoreFacade<Feature>` | 機能ごとの薄い QObject。ViewState の射影を `Q_PROPERTY` で公開し、Action ごとに `Q_INVOKABLE` を持つ。ロジックなし。150 行以内 |
| ViewState | 機能ごとの最小射影型。等価比較で変化を検知し、変化したプロパティのみ `notify` |
| `ListModelAdapter` | `IdentifiedVector` の差分（ID とリビジョン）を `QAbstractListModel` の行操作へ変換 |
| 読み取りクエリ | `core::evaluate_param(...)` 等の純粋関数のみ、ファサードから `Q_INVOKABLE` で提供可。変更は必ず `send` |
| `WindowHost` | `destination` と `path` を観測し、QML ウィンドウを生成、破棄。閉じる操作は `dismissed` Action を送る |
| `ParamValue`⇄`QVariant` | `ui/bindings/convert` に集約 |

QML の再編:

- 巨大ファイル 4 点（`SettingDialog` 1479、`MainWindow` 1379、`EasingConfigWindow` 1227、`TimelineView` 944）を 300 行以内へ分割。
- QML モジュール（URI）: `Zexium.Ui`、`Zexium.Timeline`、`Zexium.Settings`、`Zexium.Components`、`Zexium.Sdk`。
- `content/`（effects、objects、シェーダ）は実行時ロード対象のコンテンツ。`Zexium.Sdk` のベース QML にのみ依存。

---

## 10. 強制機構

`zexium_add_module()`:

```
zexium_add_module(NAME core KIND STATIC
    PUBLIC_HEADERS  <明示リスト>        # FILE_SET HEADERS（GLOB 廃止）
    SOURCES         <明示リスト>
    DEPS            （なし）
    QT              （なし）)
```

- 公開 include を `include/`、非公開 include を `src/`（PRIVATE）に自動設定。
- ターゲット別名 `zexium::<name>` を生成。
- Qt と外部ライブラリは PRIVATE を既定とし、PUBLIC は明示指定のみ許可。
- 構成時検査: Qt 非依存モジュール（`core`、`tca`、`clients`、`features`、`media`、`audio`、`script`、`engine`）の `LINK_LIBRARIES` に Qt が含まれたら `FATAL_ERROR`。
- 警告: 全モジュールで `-Wall -Wextra -Wpedantic -Werror`。V13 の抑制フラグ 4 種を廃止。

`tools/check.lua` の静的検査:

- 層の逆方向 include
- 他モジュールの `src/` への include
- `features` 内の禁止 API（`<chrono>` の `now()`、`<thread>`、`<random>`、`<filesystem>`、`<fstream>`、`<Q*>`）
- シングルトン（`static X& instance()`）
- サイズ上限: cpp 400 行、hpp 150 行、QML 300 行

テスト:

- `option(ZEXIUM_BUILD_TESTS OFF)` 配下の `modules/<m>/tests/` に置く。
- `zexium::<m>` の公開 API のみ使用。
- `Qt6::Test` は tests/ 内でのみ find。
- Qt 非依存モジュールは Qt Test を使わず doctest（ヘッダオンリー）。
- `TestStore` は失敗ハンドラを注入式にし、フレームワークに依存させない。

---

## 11. 移行フェーズ

legacy と TCA を共存させ、機能単位（垂直スライス）で置換する。各フェーズ終了時にビルドとテストが通る状態を保つ。

| Phase | 内容 | 完了条件 |
|---|---|---|
| P0 | 現行挙動の固定。イージング、補間、シリアライザ往復の特性テストを追加。依存検査を「報告のみ」で導入 | 違反数をベースライン化 |
| P1 | `cmake/` 基盤、GLOB 廃止、テスト隔離 | tests なしでビルド可能 |
| P2 | `modules/` への機械的移動（`git mv`）、include の `<zexium/…>` 化 | 既存テスト全通過 |
| P3 | `core` の Qt 非依存化（`ParamValue`、値型 Clip と Scene、`IdentifiedVector`、強い型 ID、イージング移設）。QObject の `EffectModel`、`DocumentModel` は一時的に `ui/legacy` へ退避 | core が Qt なしで単体ビルド |
| P4 | `tca` ランタイムと `TestStore` を実装。サンプル機能（カウンタ）でランタイム自体をテスト | `tca` のテスト通過（Qt 不要） |
| P5 | `clients` と `live` の骨格（`Scheduler`、`PlaybackClock`、`SettingsStorageClient`）。シングルトン廃止方針を確定 | 合成ルートで Store を生成 |
| P6 | 最小機能で型を確立: `SettingsFeature`、`About`、`ThemeController` を TCA 化。`StoreFacade` と `WindowHost` を導入 | 設定画面が Store 駆動 |
| P7 | `TransportFeature`、`MediaFeature`、`ExportFeature`、`PackagesFeature`、`ModsFeature` を移行。`media`、`audio`、`script` の Qt 除去と live 実装を同時に行う | 該当 QObject サービスを削除 |
| P8 | `TimelineFeature`、`InspectorFeature`、`Undoable`、`ListModelAdapter`。最大の移行。既存 `TimelineController` を段階的に空にする | `TimelineController` と `commands.hpp` を削除 |
| P9 | `engine`/`render` 分離（`RenderPlan` 契約）。`render` を Qt Gui 限定。`QQuickItem` を `ui` へ集約 | render が core のみに依存 |
| P10 | QML 分割と URI 整理。`content/` 抽出。`Zexium.Sdk` 化 | QML が 300 行以下 |
| P11 | 検査を強制化（失敗でビルド停止）。`-Werror`、サイズ上限、`features` 禁止 API 検査を CI に導入 | CI 緑 |

P7 進捗（部分完了。未ビルド・未テスト）:

- 完了: 5 Feature と単体テスト、`EncoderClient`/`MediaClient`/`PackageClient`/`ScriptClient`、`LiveMedia`/`LiveScript`/`LiveQt::PackageClient`、`TransportFacade`/`ExportFacade`/`PackagesFacade`、`script` の Qt 除去（`LuaHost` 廃止、`ModEngine` を `ui` へ移動）。
- 未完（P8 と同時）: `TransportService`、`TimelineExportManager`、`PackageManager`、`CoreBridge` の削除と QML・`main` の配線、live `EncoderClient`、`ModEngine` ホスト API、`AudioPluginClient`、`BakeClient`、`EffectRegistryClient`。

順序の根拠:

- P3→P4→P5 で、TCA を載せる土台（値型ドメイン、ランタイム、依存）を先に固める。
- P6 の小さな機能でパターンを確立してから、P7 以降の大きな機能へ展開する。
- P8（タイムライン）が最大のリスク。パターン確立後に着手する。

---

## 12. リスクと対策

| # | リスク | 対策 |
|---|---|---|
| K1 | テンプレート合成によるコンパイル時間と診断の読みにくさ | 機能境界で `AnyReducer` による型消去、明示的インスタンス化、concept による早期診断 |
| K2 | 大きな状態のコピーと差分検知のコスト | `State&` の直接変更、`IdentifiedVector` のリビジョン、変化のない Action では通知しない |
| K3 | 60 Hz の再生更新が Store に集中 | `Ticked` は最小 State のみ更新。`observe` の等価ゲートで再計算を抑制。計測してから最適化 |
| K4 | オーディオとレンダのリアルタイム性 | R7 の不変スナップショット方式。オーディオコールバックは Store に触れない |
| K5 | ファサードのボイラープレート | 150 行規約と機械的な形に固定。増加が問題になれば生成ツール化（D2） |
| K6 | ドラッグ中の遅延 | `DragState` による一時状態。Action から描画まで同一スレッドで完結 |
| K7 | Undo の粒度とメモリ | `Document` を COW 共有で保持するスナップショット方式。ジェスチャ単位で 1 エントリ |
| K8 | `TestStore` の差分出力 | 初版は `describe()` フック。リフレクション利用は C++26 コンパイラ対応を確認してから判断 |

---

## 13. 決定が必要な事項

| # | 論点 | 推奨 |
|---|---|---|
| D1 | `tca` を自前実装するか lager を採用するか | 自前（理由は §2.3）。lager は参照のみ |
| D2 | `StoreFacade` を手書きにするか生成にするか | 手書きで開始（P6〜P8）。重複が顕著なら `tools/` に生成を追加 |
| D3 | Undo の方式 | `Document` のスナップショット（COW） |
| D4 | `Shared` 相当（設定の横断参照） | 初版は導入しない。`SettingsState` をルートに置き、子機能へは読み取り射影を渡す |
| D5 | コレクションの永続データ構造（immer 等） | 初版は自前 `IdentifiedVector`。計測で問題が出た場合のみ導入 |
| D6 | Qt 非依存モジュールのテストフレームワーク | doctest（ヘッダオンリー） |
| D7 | Carla の扱い | `live/audio` の任意バックエンド（`ZEXIUM_AUDIO_BACKEND_CARLA`）。無効時は `NullPluginHost` |
| D8 | `aviqtl_context.hpp`（旧名称の痕跡、シングルトン） | 解決（P5）: リポジトリに該当ファイルと `Context::instance()` は存在しない。対応不要 |
| D9 | ディレクトリ名 `modules/` | 承認なら採用 |

---

## 14. 設計検証（自己批判）

| 観点 | 判定 |
|---|---|
| 2-01 公開範囲 | `include/zexium/<m>/` 以外は非公開。ui の公開面はファサードのみ |
| 2-02 virtual と継承 | virtual を使わない。依存は Client（`std::function` 構造体）で表現 |
| 2-03 テスト隔離 | `ZEXIUM_BUILD_TESTS` と `modules/<m>/tests/`。`tca/testing` は本番ターゲットにリンクしない |
| 2-04 循環依存 | 層の逆方向 include を検査で禁止。現行の循環 5 件（V2〜V5、V14）は P3〜P8 で解消 |
| 2-05 RAII | FFmpeg ハンドルはデリータ付き `unique_ptr`。Store と Effect の所有権はランタイムに集約 |
| 2-06 エラー伝播 | Client は `std::expected` を返し、Reducer が `…Failed` Action として処理 |
| 2-07 コピー回避 | Reducer は `State&`。読み取りは `const T&` と `std::span` |
| 2-09 強い型 | `ClipId`、`SceneId`、`LayerIndex`、`FrameIndex`、`CancelId` |
| 2-10 警告 | 抑制フラグ 4 種を廃止し、コード修正で解消 |

---

## 15. 次アクション

D1〜D9 の方針確定後、P1（`cmake/` 基盤と各モジュールの `CMakeLists.txt`）から実装ファイルを出力する。

---

## 16. P5 確定事項

### 16.1 追加モジュール

| モジュール | 名前空間 | 内容 | Qt |
|---|---|---|---|
| `clients` | `zexium::Clients` | `Scheduler`（= `Tca::Executor`）、`PlaybackClock`、`SettingsStorageClient`、`SettingValue`、`unimplemented<F>()` | 非依存 |
| `features` | `zexium::Features::App` | `AppFeature`（`State`、`Action`、`Feature`）。ルート Reducer の骨格 | 非依存 |
| `live/system` | `zexium::LiveSystem` | `makePlaybackClock()`（steady_clock、ドリフトなし、欠落周期を飛ばす） | 非依存 |
| `live/qt` | `zexium::LiveQt` | `QtScheduler`（QThreadPool + イベントループ）、`makeSettingsStorage()`、`resolveSettingsPath()` | Qt Core |
| `apps/zexium` | `zexium::Application` | `CompositionRoot`（`QtScheduler` と `Store<Features::App::Feature>` を所有） | — |

名前空間は実装済みの `zexium::Tca`、`zexium::Core` に合わせて PascalCase とする（§4.3 の小文字表記を置換）。`Qt` は Qt 自身の名前空間と衝突するため `LiveQt` とする。

### 16.2 Client の規約

- Client は `std::function` を持つ構造体。`virtual` 不使用。
- テスト既定値は `testValue()`。全操作が `unimplemented<F>(name)`（呼び出し時に名前を出力して異常終了）。テストは必要な操作だけを差し替える。
- ブロッキング操作（`PlaybackClock::run`、`SettingsStorageClient::load/save`）は `Effect::run` の補助スレッドからのみ呼ぶ。
- 失敗は `std::expected<_, XError>`。Reducer が `…Failed` Action へ写す。
- `SettingsStorageClient` は旧 `SettingsManager` と同一のファイルと JSON 形式を使う。P6 で `SettingsManager` を削除するまで、旧実装が唯一の書き込み主体。

### 16.3 破棄順の契約

`CompositionRoot` の宣言順は `QtScheduler`、`Store`。破棄は逆順。

1. `Store` の破棄が `RunnerCore::close()` を呼び、実行中 Effect の取り消しフラグを立てる。
2. `QtScheduler` の破棄が `QThreadPool::waitForDone()` で補助スレッドの完了を待つ。
3. `QObject` コンテキストの破棄が、キュー済みの `post` とタイマを破棄する。

補助スレッドのブロッキング処理は `Send::cancelled()` を周期的に確認する。確認しない処理は 2 で破棄を遅延させる。

### 16.4 シングルトン廃止方針

| 項目 | 決定 |
|---|---|
| 新規追加 | 禁止。`static X& instance()` を含む新規コードは受け付けない |
| 依存の取得 | 合成ルートが生成し、`Dependencies` へ登録。Reducer が Effect へ値で渡す |
| 共存期間 | 既存 13 件は移行フェーズまで残す。新規コード（`clients`、`features`、`live`）からは参照しない |
| 検査 | P11 で `tools/check.lua` が `static X& instance()` を検出して失敗（§10）。それまでは報告のみ |

| シングルトン | 移行先 | Phase |
|---|---|---|
| `SettingsManager`、`ThemeController` | `SettingsFeature` + `SettingsStorageClient` | P6 |
| `WindowManager` | `destination` 状態 + `WindowHost` | P6 |
| `CoreBridge`、`ECS` | `TransportFeature` + `PlaybackClock`、不変スナップショット | P7、P9 |
| `PackageManager` | `PackagesFeature` + `PackageClient` | P7 |
| `ModEngine`、`LuaHost` | `ModsFeature` + `ScriptClient` | P7 |
| `AudioPluginManager` | `AudioPluginClient` | P7 |
| `BakeController`、`ECSProfiler` | `BakeClient`、`engine` の注入された計測 | P7、P9 |
| `EffectRegistry` | `EffectRegistryClient`（P7 で `clients` へ追加） | P7 |
| `DocumentModel` | `core::Document`（値型）+ `ProjectFeature` | P8 |


---

## 17. P6 確定事項

### 17.1 追加と変更

| 層 | 内容 |
|---|---|
| `tca` | `Presents`（`presents<PA>(&PS::destination, Child{})`）、`Overloaded`、`Store::scoped()`（ルート全体の `ScopedStore`） |
| `clients` | `EnvironmentClient`（環境変数、ホームディレクトリ、パス区切り）。`live/qt` が `makeEnvironment()` で実装 |
| `features/settings` | `State`（`values`、`savePhase`、`failure`）、`ValueChanged`、`DraftApplied`、`WindowGeometryRecorded`、`SaveFinished`、`SaveFailed`。`defaultSettings`、`initialState`、`theme()`、`windowGeometry()` |
| `features/system_settings` | 編集中の設定 `draft` を更新する Reducer。確定と破棄は親が処理 |
| `features/about` | `State{version, codename}`。閉じる操作は親が処理 |
| `features/app` | `State::destination`（`std::variant<About, SystemSettings>`）。`AboutMenuTapped`、`SystemSettingsMenuTapped`、`DestinationDismissed` |
| `ui/bindings` | `StoreFacade`（基底）、`AppFacade`、`AboutFacade`、`SystemSettingsFacade`、`WindowHost`、`ThemeBinding`、`LegacySettingsSync`、`setting_convert` |

### 17.2 決定

| 項目 | 決定 | 理由 |
|---|---|---|
| 設定の初期読み込み | 合成ルートが同期的に読み、`initialState` へ反映。`loadRequested` Action は持たない | 起動直後の同期読み取り（`splashSize` 等）が、非同期読み込み完了を待てない |
| 保存の直列化 | `SavePhase`（idle、inFlight、inFlightWithPending）。実行中の要求は 1 件に畳み、完了時に最新値で再保存 | 古い内容が新しい内容を上書きする競合の防止 |
| 実行時専用キー | キーが `_` で始まる値は状態に保持し、保存しない（旧仕様を維持） | `_runtime_projectSampleRate` 等の既存利用 |
| `SettingsManager` | 削除せず読み取りミラーへ縮小（既定値、永続化、`load`、`save`、`setSettings` を除去）。書き込みは `LegacySettingsSync` が Store の `ValueChanged` へ転送 | 読み取り側 17 ファイルは P7〜P9 の担当機能に属する。最後の読み取り側の移行時に `LegacySettingsSync` と共に削除 |
| `ThemeController` | 削除。テーマは `theme(State)` から導出し、`ThemeBinding` が配色へ反映 | T3、§6 |
| 提示画面 | `optional<Destination>` は 1 画面のみ。About と環境設定は同時に開かない | T8。旧実装は同時表示可 |
| 環境設定の確定 | 編集内容は `draft` に保持。「適用」「OK」で `DraftApplied`。値が変化したキーのみ上書き | 旧実装は全体置換で、実行時専用キーを古い値で上書きしていた |
| ウィンドウ位置 | `WindowHost` が `WindowGeometryRecorded` を送る。保存形式は旧 `windowGeometry_<id>` と同一 | 既存設定ファイルとの互換 |
| プラグイン探索パスの区切り | `EnvironmentClient::listSeparator`（POSIX は `:`、Windows は `;`） | 旧実装は Windows でも `:` 固定 |

### 17.3 挙動の差

- バージョン情報画面の開発コード名は `VERSION_CODENAME`。旧実装はコンテキストプロパティ未定義のため常に "Rolling Release" を表示。
- バージョン情報画面はメインウィンドウ中央へ配置せず、保存位置または既定位置（400, 300）に開く。
- 環境設定とバージョン情報は同時に開かない。
- 終了時のウィンドウ位置保存は、`aboutToQuit` で送信した保存 Effect が開始前に取り消された場合に失われる。

### 17.4 残存シングルトン

`SettingsManager`（ミラー）、`WindowManager`（`main`、`timeline`、`launcher` 等 P8 以降のウィンドウを担当）、その他 P5 §16.4 の表のとおり。
