# MCP サーバー

`ExtensionChange.exe --mcp` で MCP サーバーとして起動します。stdio で JSON-RPC を改行区切りでやり取りし、GUI は開きません。

ツール:

| 名前 | 内容 |
| --- | --- |
| `list_actions` | 利用できる操作の一覧を返す |
| `convert` | `action`、`files`、`output_dir` を指定して変換する |
| `create_plugin` | JS / C# / Rust のプラグイン雛形を作る |

インストール先の exe:

```powershell
$exe = Join-Path (Get-AppxPackage -Name ExtensionChange).InstallLocation "ExtensionChange.exe"
$exe
```

MCP クライアントの設定例:

```json
{
  "mcpServers": {
    "extension-change": {
      "command": "C:\\Program Files\\WindowsApps\\...\\ExtensionChange.exe",
      "args": ["--mcp"]
    }
  }
}
```

`convert` の引数:

```json
{
  "action": "my-resize/resize",
  "files": ["C:\\work\\sample.png"],
  "output_dir": "C:\\work\\out",
  "options": { "width": 1280, "keep": true }
}
```

`output_dir` を省略するか空にすると、入力ファイルと同じフォルダへ出力します。

`options` には、`list_actions` が返す `options` の `id` をキーにして値を渡します。省略した項目は既定値になります。`list_actions` は各操作の `menu`、`extensions`、`options` も返します。

`create_plugin` は `%LOCALAPPDATA%\ExtensionChange\plugins\<id>\` に雛形を作ります。`runtime` は `js`、`csharp`、`rust`。`handler` は JS のときに `image`、`video`、`audio`、`font`、`schematic`、`custom` を選びます。`runtime` が `rust` なら `upload` も選べ、アップロード用の雛形ができます。

```json
{
  "id": "pdf-tools",
  "name": "PDFツール",
  "category": "PDFに変換",
  "extensions": ["pdf"],
  "actions": [
    { "id": "png", "name": "PNGに変換" }
  ],
  "runtime": "js",
  "handler": "custom"
}
```

作成後はプラグイン設定から再読み込みします。C# / Rust は生成されたプロジェクトをビルドして exe をプラグインのフォルダへ置きます。

MCP サーバーはローカル専用で、認証はありません。起動できるプロセスは、このアプリの権限でファイルを読み書きできます。
