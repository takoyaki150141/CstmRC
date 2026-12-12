# プラグイン雛形

C# と Rust のネイティブプラグインの雛形です。どちらも入力ファイルを `-copy` 付きの名前でコピーします。変換処理は `Program.cs` または `src/main.rs` を書き換えてください。アップロード用の Rust 雛形は `upload-plugin` にあります。

## C#

```powershell
cd csharp-plugin
dotnet publish -c Release
$dst = "$env:LOCALAPPDATA\ExtensionChange\plugins\csharp-copy"
New-Item -ItemType Directory -Force $dst
Copy-Item bin\Release\net8.0\win-x64\publish\Plugin.exe $dst
Copy-Item plugin.json $dst
```

`dotnet publish` は自己完結の単一 exe を作ります。利用者に .NET のインストールは要りません。NativeAOT にする場合は `-p:PublishAot=true` を付けます。

## Rust

```powershell
cd rust-plugin
cargo build --release
$dst = "$env:LOCALAPPDATA\ExtensionChange\plugins\rust-copy"
New-Item -ItemType Directory -Force $dst
Copy-Item target\release\plugin.exe $dst
Copy-Item plugin.json $dst
```

## プロトコル

ホストは exe を起動し、stdin に要求 JSON を1つ渡します。プラグインは stdout に1行1イベントの JSON を返します。

要求の主な項目:

| 項目 | 内容 |
| --- | --- |
| `actionId` | 選ばれた操作の id |
| `pluginDir` | プラグインのフォルダ |
| `hostDir` | ホストの exe があるフォルダ |
| `ffmpeg` | 同梱 FFmpeg のパス。見つからなければ null |
| `outputDir` | 出力先。未指定なら null |
| `files` | `name`、`path`、`ext`、`size` を持つ配列 |

イベント:

```json
{"type":"log","message":"..."}
{"type":"progress","value":0.5}
{"type":"done","input":"C:\\...\\a.txt","output":"C:\\...\\a-copy.txt"}
{"type":"url","url":"https://example.com/file"}
{"type":"error","message":"..."}
```

`outputDir` が null のときは、入力ファイルと同じフォルダへ出力します。`done` のパスは絶対パスにします。イベント以外の行はログとして扱います。

ネイティブプラグインは sandbox なしで動きます。信頼できるコードだけを入れてください。

## アップロードの雛形

アップロード先は同梱していません。`upload-plugin` の `upload()` を実装すると、自分のサービスに合わせたネイティブプラグインを作れます。`plugin.json` は次の形です。

```json
{
  "id": "my-upload",
  "name": "My Upload",
  "category": "アップロード",
  "extensions": ["*"],
  "actions": [
    { "id": "upload", "name": "アップロード" }
  ],
  "runtime": "rust",
  "entry": "plugin.exe"
}
```

`main.rs` では、要求の `files` を1つずつ送信し、返ってきた URL を `url` イベントで返します。

```rust
for file in &request.files {
    let url = upload(&file.path)?;
    emit(json!({ "type": "url", "url": url }));
}
```

`upload()` の中身はサービスごとに書きます。認証情報は exe に埋め込まず、プラグインのフォルダの設定ファイルから読むと差し替えやすくなります。ホストは受け取った URL をクリップボードへコピーします。
