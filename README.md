<p align="center">
  <img src="./assets/splash.svg" width="256">
</p>

<p align="center"><b>zexium</b></p>

## zexiumとは

<img src="./assets/screenshot.webp">

**AviUtl 1.10** & **ExEdit 0.92**の操作感を踏襲しつつ、**AviUtlを超える性能**を持つ動画編集ソフトを開発するプロジェクトです。

### 主な特徴

- AviUtlに酷似したUI
- GPUを使った**高速で強力なエフェクト**
- VST3やLV2等の**音声エフェクト**に対応
- **Linux**、**Windows**、**macOS**に対応

## インストール手順

1. Linuxの場合、以下の依存関係をインストールします：
   - Qt6全般、LuaJIT、Vulkan実装（Mesa等）、FFmpeg、Carla、libc++
2. [リリースページ](https://github.com/zexium-org/zexium/releases)からお使いのPCに最適なビルドをダウンロードします。
3. ファイルを展開し、`zexium` に実行権限を付与して実行します。

> [!NOTE]
> Linuxユーザーの場合、Arch Linux相当の最新環境を要求します。Ubuntu等の他のディストリビューションをご利用の方は、[Distrobox](https://distrobox.it/)でArch Linuxコンテナを作成し、その中でzexiumを実行することを強く推奨致します。

## ビルド手順

ビルド操作は `just` に統一しています。実装は `tools/` 配下の LuaJIT モジュールです。

| コマンド | 内容 |
| --- | --- |
| `just prepare` | 依存関係の導入、アイコン定義の生成 |
| `just build [Debug\|Release\|Asan] [version] [codename]` | ビルド、パッケージ化、`dist/` への圧縮 |
| `just run [args...]` | `build/` の実行ファイルを起動 |
| `just check [options...]` | qmllint、Clazy、Clang-Tidy、Cppcheck |
| `just fmt` | clang-format、qmlformat |
| `just clean` | 生成物の削除 |
| `just clean comments` | ソースコメントの除去 |
| `just export` | `tools/export.lua` の実行 |

`check` のオプション: `--full` `--fix` `--xml` `--level=all` `--jobs=N` `--build-dir=DIR` `--import-path=DIR` `--clazy-level=2` `--suppress=FILE` `--skip-{qml,clazy,tidy,cppcheck}`

コンパイル設定は `CMakePresets.json` で管理します（`<arch|xcode|msys2>-<debug|release|asan>`、asan は msys2 非対応）。テストは `ctest --preset arch-asan` で実行します。

環境変数: `zexium_OFFLINE=1`（依存関係の取得を省略）

初回の事前導入:

| OS | コマンド |
| --- | --- |
| Linux | `sudo pacman -S --needed just luajit git`（ビルドは Arch Linux のホスト環境が対象） |
| macOS | `brew install just luajit git` |
| Windows (MSYS2 UCRT64) | `pacman -S git mingw-w64-ucrt-x86_64-just mingw-w64-ucrt-x86_64-luajit` |

```bash
git clone https://github.com/zexium-org/zexium.git
cd zexium
just prepare
just build
just run
```

## 関連リンク

zexiumは、多くの素晴らしいプロジェクトの上に成り立っています。

| プロジェクト | ライセンス | 役割 |
| :--- | :--- | :--- |
| AviUtl | 非自由 | リスペクト元 |
| Carla | GPLv2+ | 音声エフェクト（VST3/LV2等）のホスト |
| FFmpeg | GPLv2+ | 動画・音声のデコード / エンコード |
| LuaJIT | MIT | 高速なスクリプトエンジン |
| Qt | GPLv3 | UI/UXフレームワーク |
| Zrythm | AGPLv3 | 音声プラグイン実装の参考 |
| Remix Icon | Remix Icon License | シンボルアイコン |

## ライセンス

zexiumは[GNU Affero General Public License](https://www.gnu.org/licenses/agpl-3.0.txt)に基づいて公開されています。

zexium内で使用されている[Remix Icon](https://remixicon.com/)は[Remix Icon License](https://raw.githubusercontent.com/Remix-Design/RemixIcon/refs/heads/master/License)に基づいて提供されています。
