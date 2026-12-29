# Zexium リファクタリング計画

基準: neoutl `9149cfe`（2026-12-28監査）。main（Qt/C++）は対象外。
順序: 0→1→3→4→5→6→2→7（C++化を後ろ倒し。境界の二度作り回避）

## 現状
- 本体src 35,027行（ui 13,439 / ecs 9,591 / renderer 5,010）、crates側はAPI+プラグイン分離済み
- 依存逆流6箇所のみ。GUI結合は本体に閉じている
- wgpu結合: 本体14+crates19ファイル。プラグインABIは生ポインタ
- Carla不在。音声は別プロセス分離済み。C++化対象はFFmpegのみ
- CIはreleaseビルドのみ（fmt/clippy/test無し）

## 段0 名前空間移行
NeoUtl→Zexium全面置換（識別子1,128箇所+SDK）。先に決定: プロジェクト形式・プラグインABI互換を切るか。
DoD: neoutl識別子ゼロ、ビルド通過。

## 段1 crates化
逆流6箇所解消後、ecs/project/renderer/audio/extensionsをクレート化。ui/appは最後。src/削除。
DoD: src/消滅、各クレート単独check通過、500行以上ファイルの分割方針明記。

## 段3 just/lua+CI
ngpu方式へ寄せる。CIにfmt/clippy/test追加。
DoD: just一発で検証、CI 3OS判定。
実施: justfile＋scripts/build.lua新設、build.yml作り直し（Codebergリリース除去→GitHubリリース、check 3OS *-latest、成果物名zexium化）。workflowはユーザー手作業push待ち、hosted CI判定未取得。

## 段4 GUI剥離+TCA+MCP（本丸）
操作カタログを先に作り、UIとMCPが同じActionを叩く。CommandIdを土台に細粒度操作を列挙。
DoD: GUI無しで全操作がMCP経由で実行可能（モジュール化の証明）。操作カタログ網羅テスト。
実施: `zexium-session`新設。MCPとシェルは`Workspace::apply`経由で`EcsWorld`を編集。模擬モデル`HeadlessState`廃止。
残: 拡張機能の保存・読込イベント、カメラ値の保存（schemaに項目なし）。

## 段5 ephekta置換
renderer+media側wgpuをephekta（一部ngpu）へ。プラグインABI生ポインタ→ngpu import設計が先。
DoD: wgpu依存ゼロ、WARP id1332判定取得。
実施: テキストをfontique＋ab_glyphのCPU描画へ置換、wgpu依存ゼロ。
残: `displacement_map_*`のマップ入力（`run_plugin_effect`が常に`None`を渡す）、WARP判定。

## 段6 FFmpeg接続
HWデコード面→ephekta受け渡し。
DoD: RAMコピー無しでプレビュー、4K実測。
残: 実機でのゼロコピー確認、4K実測。

## 段2 C++23化
FFmpegクレートをC++23へ。接続面確定後に実施。
DoD: 挙動不変、FFI境界テスト。
実施: `bridge.rs`にエンコード→デコード往復・エラー伝播テストを追加。

## 段7 GUI
contixion TCA上に構築。
DoD: 旧GUI（AviQtl / NeoUtl）操作の全再現。
実施: `zexium-shell`をAviQtlの画面構成で再構築（メニュー、タブ、プレビュー＋ハンドル、プロパティ、タイムライン）。contixionへCanvas・画像ノード・`Shell`フックを追加し、位置指定メニューの当たり判定を修正。ngpuの`VkQueue`切替時の待ちとコピー時のレイアウト遷移を修正。ecsの版番号更新漏れを修正。
部品: タイムラインとプレビュー操作ハンドル（Canvas自前描画）以外はcontixionの部品（button、checkbox、disclosure、tabs、number_field、text_field、picker、dialog、underlay、list_view、scroll_view、slider、split_view、progress_bar、swatch）。
残:
- contixionの反映後、`Cargo.toml`の`[patch]`を削除し`Cargo.lock`を更新
- 保存確認は`dialog`。`alert_dialog`は内部ボタンへ操作を配線できないため未使用
- 未確認: メディア読込、ファイルダイアログ、書き出し、音声出力、IME、設定ダイアログ、Windows
- エフェクト移植（エフェクト・オブジェクトのみ、Slang）: 13種実装（invert、sepia、monocolorization、posterize、exposure、gamma_correction、linear_transfer、highlights_shadows、opacity、tint、circle/hexagon/triangle_mosaic）
- エフェクトの実行文脈: uniform末尾の`EffectFrame`で時刻と外接矩形を渡す。in_out_fade、repeat_opacity、polar_transform、arc_bendを追加（計17種）。外接矩形は画面上の軸平行矩形のため、回転したオブジェクトでは回転前に適用する方式と一致しない
- エフェクト移植の残り: 画像エフェクトの大半、音声エフェクト、図形
- オブジェクト名「Camera」が未翻訳
- ngpu: swapchain画像の遷移で同期検証`SYNC-HAZARD-WRITE-AFTER-READ`
