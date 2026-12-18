# CstmRC

Windows 11 / Windows 10 の右クリックメニューからファイルを変換するツールです。画像、動画、音声、フォント、3D メッシュ、Minecraft の構造物、文書に対応しています。変換の手順は JS プラグインで追加できます。C# と Rust のネイティブプラグインにも対応しています。

ファイルを好きなサービスへアップロードし、返ってきた URL をクリップボードへコピーする枠組みもあります。アップロード先は同梱していません。

## 必要環境

- Windows 10 2004（19041）以降 / Windows 11
- インストール時の管理者権限
- ビルドする場合: Rust stable (MSVC)、Windows SDK、Go（`schem-convert.exe` を再ビルドするときだけ）

利用者側に FFmpeg、Python、Go のインストールは不要です。FFmpeg と `schem-convert.exe` はパッケージに同梱します。

## インストール

配布 zip を展開して `install.bat` を実行します。UAC の確認後、証明書の信頼とインストールが行われます。

PowerShell から直接入れる場合:

```powershell
irm https://github.com/takoyaki150141/CstmRC/releases/latest/download/install_online.ps1 | iex
```

UAC の確認後、証明書の信頼、インストール、右クリックメニューの登録まで自動で行います。App Installer 経由で入れるため、そのまま自動更新の対象になります。

旧版の Extension Change が入っている場合は、旧パッケージを削除し、`%LOCALAPPDATA%\ExtensionChange` の設定とプラグインを `%LOCALAPPDATA%\CstmRC` へ引き継ぎます。

ソースから入れる場合:

```powershell
powershell -ExecutionPolicy Bypass -File packaging\install.ps1
```

Windows 11 では新しい右クリックメニュー、Windows 10 ではクラシック右クリックメニューに登録します。クラシック側はインストール時に現在のユーザーのレジストリへ登録します。

自動更新の仕組みと注意点は [docs/usage.md](docs/usage.md#自動更新) にあります。

## 使い方

エクスプローラーでファイルを右クリックし、「変換」から目的の分類を選びます。アップロード用の操作は「アップロード」メニューに出ます。

くわしい操作、アップロード、自動更新は [docs/usage.md](docs/usage.md) を読んでください。

## ドキュメント

| ファイル | 内容 |
| --- | --- |
| [docs/usage.md](docs/usage.md) | 使い方、アップロード、その他の形式、自動更新 |
| [docs/formats.md](docs/formats.md) | 対応形式と制限 |
| [docs/plugins.md](docs/plugins.md) | プラグインの書き方（JS / C# / Rust）、セキュリティ |
| [docs/mcp.md](docs/mcp.md) | MCP サーバー |
| [docs/releasing.md](docs/releasing.md) | 配布用パッケージとリリースの手順 |
| [templates/README.md](templates/README.md) | プラグイン雛形の使い方 |

## 構成

```
crates/core      マニフェスト、設定、プラグイン探索
crates/host      Slint GUI、QuickJS / ネイティブ実行、画像・動画・音声・フォント変換
crates/shell_ext IExplorerCommand の COM DLL
plugins/         同梱プラグイン
templates/       C# / Rust のプラグイン雛形
tools/schem-convert  Minecraft 構造物の変換ヘルパー（Go）
packaging/       MSIX マニフェスト、インストーラ
```

GUI は Slint で組み、ソフトウェアレンダラーを使います。WebView と GPU を使わないため、常駐メモリは小さく済みます。

画像と動画と音声は FFmpeg、フォントは Rust の `woff` クレート、Minecraft は同梱の `schem-convert.exe` を使います。

## ライセンス

MIT
