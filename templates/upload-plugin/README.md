# アップロードプラグインの雛形

ファイルをサービスへ送り、返ってきた URL をホストへ渡すための Rust の雛形です。`src/main.rs` の `upload()` を自分のサービスに合わせて実装します。

```powershell
cargo build --release
$dst = "$env:LOCALAPPDATA\ExtensionChange\plugins\upload-template"
New-Item -ItemType Directory -Force $dst
Copy-Item target\release\plugin.exe $dst
Copy-Item plugin.json $dst
```

設定はプラグインのフォルダの `config.json` から読みます。認証情報を exe に埋め込まず、このファイルに置くと差し替えやすくなります。

`upload()` が返した URL は `{"type":"url","url":"..."}` としてホストへ渡り、ホストがクリップボードへコピーします。複数の URL を返した場合は改行で区切ってすべてコピーします。

アップロードはネイティブプラグインの権限で動きます。送信先と送る内容は自分のコードで決めてください。
