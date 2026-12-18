# プラグイン

同梱プラグインはパッケージ内の `plugins` にあり、アプリの更新と一緒に更新されます。追加のプラグインは `%LOCALAPPDATA%\ExtensionChange\plugins\<id>\` に置きます。このフォルダは MSIX の更新では消えないので、自分で入れたプラグインや設定はそのまま残ります。

JS プラグインは `plugin.json` と `index.js`、ネイティブプラグインは `plugin.json` と `entry` の exe を置きます。

`plugin.json` の例:

```json
{
  "id": "image-convert",
  "name": "画像変換",
  "category": "画像に変換",
  "extensions": ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico"],
  "actions": [
    { "id": "png", "name": "PNGに変換" },
    { "id": "jpg", "name": "JPGに変換" }
  ],
  "entry": "index.js"
}
```

`category` は右クリックメニューの分類名です。プラグイン全体に付けると全アクションに適用され、アクション側の `category` で上書きできます。`"category": "PDFに変換"` のように新しい名前を書けば、コードを変えずに新しい分類を追加できます。既知の分類は「動画に変換」「音声に変換」「画像に変換」「フォントに変換」「構造物に変換」の順に並び、それ以外は名前順になります。`"アップロード"` で始まる分類は、変換とは別のトップレベルメニューに出ます。

`menu` はトップレベルメニューを明示するときの項目です。`"変換"` か `"アップロード"` を書きます。省略すると、分類名が `"アップロード"` で始まるときだけアップロード側に入ります。

`extensions` はプラグイン全体の対応拡張子です。アクション側にも書くと、そのアクションだけ拡張子を変えられます。たとえば同じプラグインで、PNG 向けの操作と SVG 向けの操作を分けられます。

`runtime` を省略すると `js` になります。値は `js`、`native`、`csharp`、`rust` のいずれかです。`csharp` と `rust` はどちらもネイティブプラグインとして扱い、プラグインの exe をホストが起動します。

## オプション

アクションは `options` で入力欄を宣言できます。ホスト画面の「オプション」に並び、実行時にプラグインへ渡されます。

```json
{
  "id": "resize",
  "name": "Resize",
  "extensions": ["png"],
  "actions": [
    {
      "id": "resize",
      "name": "リサイズ",
      "options": [
        { "id": "width", "label": "幅", "type": "number", "default": 1280 },
        { "id": "keep", "label": "縦横比を保つ", "type": "bool", "default": true },
        { "id": "mode", "label": "方式", "type": "select", "choices": ["fit", "crop"], "default": "fit" },
        { "id": "folder", "label": "保存先", "type": "folder" },
        { "id": "note", "label": "メモ", "type": "text", "placeholder": "空欄でも可" }
      ]
    }
  ],
  "runtime": "rust",
  "entry": "plugin.exe"
}
```

`type` は `text`、`number`、`bool`、`select`、`folder`、`file` です。省略すると `text` になります。`select` は `choices` の一覧から選びます。`folder` と `file` は「参照」ボタンで選びます。

入力値は操作ごとに `%LOCALAPPDATA%\ExtensionChange\config.json` の `options.<プラグインid>/<アクションid>` に保存され、次回その操作を開いたときに復元されます。

## JS プラグイン

`index.js` は関数を1つ export します。

```js
module.exports = function (ctx) {
  for (let i = 0; i < ctx.files.length; i++) {
    const file = ctx.files[i];
    const out = ctx.convert(file, ctx.action, { quality: 92 });
    ctx.log(file.name + " -> " + out);
    ctx.progress((i + 1) / ctx.files.length);
  }
};
```

`ctx` で使えるもの:

| 名前 | 内容 |
| --- | --- |
| `action` | 選ばれた操作の id |
| `files` | 対象ファイルの一覧。`name`、`path`、`ext`、`size` を持つ |
| `outputDir` | 出力先。未指定なら空文字 |
| `options` | 操作に宣言したオプションの値。キーはオプションの `id` |
| `log(message)` | ログへ1行追加する |
| `progress(value)` | 進捗を 0 から 1 で指定する |
| `url(text)` | URL を結果として返す。ホストがクリップボードへコピーする |
| `convert(file, format, options)` | 画像を変換し、出力パスを返す |
| `video(file, format, options)` | 動画を変換し、出力パスを返す |
| `audio(file, format, options)` | 音声を変換し、出力パスを返す |
| `font(file, format, options)` | フォントを変換し、出力パスを返す |
| `schematic(file, format, options)` | Minecraft の構造物を変換し、出力パスを返す |
| `mesh(file, format, options)` | OBJ / PLY / OFF のメッシュを変換し、出力パスを返す |
| `excelToCsv(file)` | Excel を CSV に変換する |
| `csvToExcel(file)` | CSV を Excel に変換する |
| `markdownToHtml(file)` | Markdown を HTML に変換する |
| `markdownToEpub(file)` | Markdown を EPUB に変換する |
| `markdownToText(file)` | Markdown の記法を外してテキストにする |
| `textToMarkdown(file)` | プレーンテキストを Markdown として保存する |
| `name(file, ext)` | 保存先のパスだけを決める |

画像の `format` は `png`、`jpg`、`webp`、`bmp`、`gif`、`tiff`、`ico`、`avif`、`jxl`、`tga`、`pnm`、`qoi` です。`options.quality` は JPG の品質です。

動画の `format` は `mp4`、`mp4copy`、`mkv`、`mov`、`avi`、`m4v`、`wmv`、`flv`、`ts`、`mpg`、`webm`、`prores`、`hevc`、`av1`、`gif`、`jpeg`、`png`、`mp3`、`wav`、`aac`、`m4a`、`flac`、`ogg`、`opus`、`wma`、`aiff`、`alac`、`ac3` です。

音声の `format` は `mp3`、`wav`、`flac`、`ogg`、`m4a`、`opus`、`aac`、`wma`、`aiff`、`alac`、`ac3`、`eac3` です。

フォントの `format` は `ttf`、`otf`、`woff`、`woff2` です。

構造物の `format` は `litematica`、`schem`、`bp`、`nbt`、`schematic` です。3D の `format` は `obj`、`ply`、`off` です。

JS プラグインは QuickJS の sandbox で動きます。ファイルの読み書き、ネットワーク、環境変数、プロセス起動は API に出していません。

## C# / Rust のネイティブプラグイン

`templates/csharp-plugin` と `templates/rust-plugin` に入力ファイルをコピーする雛形があります。exe はプラグインのフォルダに置きます。

C# のビルド:

```powershell
cd templates\csharp-plugin
dotnet publish -c Release
$dst = "$env:LOCALAPPDATA\ExtensionChange\plugins\my-native"
New-Item -ItemType Directory -Force $dst
Copy-Item bin\Release\net8.0\win-x64\publish\Plugin.exe $dst
Copy-Item plugin.json $dst
```

`dotnet publish` は自己完結の単一 exe を作るので、利用者に .NET のインストールは要りません。NativeAOT にする場合は `-p:PublishAot=true` を付けます。

Rust のビルド:

```powershell
cd templates\rust-plugin
cargo build --release
$dst = "$env:LOCALAPPDATA\ExtensionChange\plugins\my-native"
New-Item -ItemType Directory -Force $dst
Copy-Item target\release\plugin.exe $dst
Copy-Item plugin.json $dst
```

ネイティブプラグインの `plugin.json`:

```json
{
  "id": "my-native",
  "name": "My Native",
  "extensions": ["txt"],
  "actions": [
    { "id": "copy", "name": "Copy" }
  ],
  "runtime": "rust",
  "entry": "plugin.exe"
}
```

`entry` はプラグインのフォルダからの相対パスで、exe を指定します。

ホストはプラグインの exe を起動し、stdin に JSON を1つ渡します。プラグインは stdout に1行1イベントの JSON を返します。stderr は失敗時のエラー表示に使います。

要求:

```json
{
  "protocol": 1,
  "pluginId": "my-native",
  "pluginName": "My Native",
  "actionId": "copy",
  "actionName": "Copy",
  "pluginDir": "C:\\...\\plugins\\my-native",
  "hostDir": "C:\\Program Files\\WindowsApps\\...",
  "ffmpeg": "C:\\...\\ffmpeg.exe",
  "outputDir": null,
  "options": { "width": 1280, "keep": true },
  "files": [
    { "name": "a.txt", "path": "C:\\...\\a.txt", "ext": "txt", "size": 12 }
  ]
}
```

返すイベント:

```json
{"type":"log","message":"copied a.txt"}
{"type":"progress","value":0.5}
{"type":"done","input":"C:\\...\\a.txt","output":"C:\\...\\a-copy.txt"}
{"type":"url","url":"https://example.com/file"}
{"type":"error","message":"..."}
```

`done` の `input` と `output` は絶対パスにします。`outputDir` が null のときは、入力ファイルと同じフォルダへ出力します。イベント以外の行はログとして扱います。

ネイティブプラグインはホストと同じ権限で動きます。ファイル、ネットワーク、プロセス起動、Win32 API を自由に使えます。その代わり、JS の sandbox はありません。信頼できるプラグインだけを入れてください。

## アップロード用のプラグイン

`plugin.json` の `category` を `"アップロード"` にすると、右クリックメニューの「アップロード」に出ます。ホストはプラグインが返した URL をクリップボードへコピーします。

Rust の雛形は `templates/upload-plugin` にあります。`upload()` を自分のサービスに合わせて実装し、`{"type":"url","url":"..."}` を返します。JS プラグインでは `ctx.url()` を呼べますが、sandbox にネットワークがないため、実際の送信はネイティブプラグインで行います。

## セキュリティ

JS プラグインは QuickJS の sandbox で動き、能力はホストが渡した関数だけに限られます。変換できる入力は右クリックで選ばれたファイルだけで、出力先も GUI で指定した場所か元のフォルダに限ります。1回の実行にメモリ 64MB、時間 30分の上限を掛けています。

C# / Rust のネイティブプラグインは別プロセスで動きますが、sandbox はありません。ホストと同じユーザー権限でファイル、ネットワーク、プロセス起動を使えます。信頼できるプラグインだけを入れてください。ホストは 30分でプラグインを停止します。

アップロードもネイティブプラグインが行います。送信先と送る内容はプラグインが決めるため、アップロード用のプラグインも信頼できるものだけを使ってください。

同梱の `schem-convert.exe` は固定の引数で呼びます。JS プラグインから任意のコマンドは実行できません。

配布する場合、自己署名証明書の信頼を利用者に求めます。証明書を配りたくない場合は、正規のコード署名証明書を用意してください。
