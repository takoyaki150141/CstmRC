# リリースの作り方

配布用の MSIX と zip を作り、GitHub Releases へ載せるまでの手順です。開発者向けの内容で、利用者には関係ありません。

## 準備

- Rust stable（MSVC）
- Windows SDK 10（`makeappx.exe` と `signtool.exe` を使う）
- 署名用の証明書（`CN=CstmRC`）。初回はビルド時に `CurrentUser\My` へ自動で作られます
- FFmpeg と `schem-convert.exe`（同梱する場合）
- GitHub CLI（`gh`）へログイン済み

ビルド自体に管理者権限は要りません。インストールする側だけ、証明書を信頼するために管理者権限が要ります。

## 1. MSIX と配布 zip を作る

```powershell
powershell -ExecutionPolicy Bypass -File packaging\make_release.ps1 -Build
```

`make_release.ps1` は中で `packaging\build_prebuilt.ps1` を呼び、次のものを作ります。

| 出力 | 内容 |
| --- | --- |
| `dist\CstmRC.msix` | アプリ本体 |
| `dist\CstmRC.cer` | 公開証明書（秘密鍵は含まない） |
| `dist\CstmRC.appinstaller` | 自動更新用の設定 |
| `dist\CstmRC-<version>.zip` | 上の3つと `install.bat`、`install_prebuilt.ps1`、`register_classic.ps1`、`install_online.ps1`、`migrate_data.ps1` |

すでに MSIX と証明書がある場合は `-Build` を付けません。その場合は `build_prebuilt.ps1` が走らないので、速く終わります。

## 2. 同梱物を確かめる

`build_prebuilt.ps1` は、ステージ（`%LOCALAPPDATA%\CstmRC\stage`）に次を入れます。

- `CstmRC.exe`
- `shell_ext.dll`（`target\release\cstmrc_shell.dll` を改名したもの）
- `plugins\`（リポジトリ同梱のプラグイン）
- `AppxManifest.xml` と `Images\`

FFmpeg と `schem-convert.exe` は、見つかったときだけ入ります。見つからないと警告が出て、動画・音声と Minecraft 構造物の変換は使えません。FFmpeg の場所は `CSTMRC_FFMPEG`、PATH、`C:\bin\ffmpeg.exe` の順で探します。

個人用のプラグイン（`personal\` 以下）は `plugins\` に入れていないため、リリースには含まれません。自分だけで使う実装は、配布 zip の `user-plugins\<id>\` に置き、`install_prebuilt.ps1` で `%LOCALAPPDATA%\CstmRC\plugins` へコピーする形にすると、MSIX を更新しても消えません。パッケージの `plugins\` に入れると、そのプラグインを含まない版へ更新したときに失われます。

## 3. 署名を確かめる

MSIX は `CN=CstmRC` の証明書で署名します。`CurrentUser\My` に秘密鍵付きの証明書があればそれを使い、無ければ作り直します。

```powershell
Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq 'CN=CstmRC' }
```

`signtool` がストアの証明書で失敗したときは、一時的な PFX を書き出して署名し、終わったら削除します。`make_release.ps1` はこの手順まで含んでいます。

## 4. GitHub Releases へ載せる

タグは `v<version>`、リリース名は `CstmRC <version>` です。

```powershell
gh release create v0.14.0 `
  dist\release\CstmRC.msix `
  dist\release\CstmRC.cer `
  dist\release\CstmRC.appinstaller `
  dist\release\CstmRC-0.14.0.zip `
  dist\release\install_online.ps1 `
  dist\release\migrate_data.ps1 `
  --title "CstmRC 0.14.0" `
  --notes "変更点を書く"
```

`CstmRC.appinstaller` の中の URL は、`releases/latest/download` を指しています。このファイルを Latest のリリースへ置くと、App Installer 経由で入れた利用者へ自動更新が届きます。

## 更新の知らせ方

アプリは起動時と6時間ごとに、`CstmRC.appinstaller` を取得して `MainPackage` の `Version` を現在の版と比べます。新しい版があれば、画面の上部にバナーを出します。

- 「更新する」は `ms-appinstaller:?source=<appinstaller>` を開き、App Installer に更新させます。
- App Installer は、アプリを `.appinstaller` 経由で入れた場合だけ動きます。`Add-AppxPackage -Path <msix>` で直接入れた場合は、バナーからは更新できません。
- 確認先は `%LOCALAPPDATA%\CstmRC\config.json` の `update_url`、有効・無効は `update_check` で変えられます。既定は GitHub Releases の Latest です。
- 取得には `curl.exe` を使います。独自の配布先にする場合も、同じ形の appinstaller を置けば動きます。

バナーを試すときは、`update_url` を手元の appinstaller に向け、`Version` を現在より大きくします。

```json
{
  "update_check": true,
  "update_url": "file:///C:/work/fake-update.appinstaller"
}
```

## 5. 公開後の確認

- リリースのアセットが4つそろっていること
- `CstmRC.appinstaller` を開いてインストールできること
- 右クリックメニューの「変換」と「アップロード」が出ること

## アンインストール

```powershell
powershell -ExecutionPolicy Bypass -File packaging\uninstall.ps1
```

`-Purge` を付けると、設定、プラグイン、署名証明書も削除します。

## 補足

- `install_prebuilt.ps1` と `install_online.ps1` は、旧版 `ExtensionChange` のパッケージ、旧 HKCU 登録（`ContextMenuHandlers\ExtensionChange` / `ExtensionChangeUpload` と旧 CLSID）を削除し、`migrate_data.ps1` で `%LOCALAPPDATA%\ExtensionChange` の `config.json`、`plugins`、`tools`、`ffmpeg` を `%LOCALAPPDATA%\CstmRC` へ移します。
- 自己署名証明書を使うため、利用者には初回だけ証明書の信頼を求めます。正規のコード署名証明書があれば、そちらに差し替えてください。
- 旧版を MSIX の直接インストールで入れている場合、自動更新の対象外です。新しい `install.bat` で一度入れ直すと対象になります。
- ソースから `packaging\install.ps1` で入れた場合も、自動更新の対象外です。
