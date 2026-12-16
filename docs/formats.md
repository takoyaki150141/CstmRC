# 対応形式

## 画像

- 入力: PNG / JPG / WebP / BMP / GIF / TIFF / ICO / HEIC / HEIF / AVIF / JPEG XL / TGA / PNM / QOI
- 出力: PNG / JPG / WebP / BMP / GIF / TIFF / ICO / AVIF / JPEG XL / TGA / PNM / QOI
- HEIC / HEIF と AVIF / JPEG XL は FFmpeg で変換します。

## 動画

- 入力: MP4 / MKV / MOV / AVI / WebM / M4V / WMV / FLV / TS / M2TS / MPG / VOB / 3GP / OGV / MXF / HEVC / AV1 / IVF
- 出力: MP4 / MKV / MOV / AVI / M4V / WMV / FLV / TS / MPG / WebM / ProRes (MOV) / HEVC (MP4) / AV1 (MKV) / GIF / JPEG（先頭フレーム）
- 音声出力: MP3 / WAV / AAC / M4A / FLAC / OGG / OPUS / WMA / AIFF / ALAC / AC3
- MP4 と MKV はコーデックを変えずにコンテナだけ変換できます。コピーに失敗した場合は H.264 で再エンコードします。
- M2TS と AV1 は MP4 へ変換できます。

## 音声

- 入力: MP3 / WAV / FLAC / OGG / M4A / AAC / OPUS / WMA / AIFF / AC3 / EAC3 / MKA
- 出力: MP3 / WAV / FLAC / OGG / M4A / OPUS / AAC / WMA / AIFF / ALAC / AC3 / EAC3 / MOV（音声）

## フォント

- TTF / OTF / WOFF / WOFF2
- TTF と OTF の相互変換は行いません。同じアウトラインのままコンテナだけ変えます。

## Minecraft の構造物

- `.nbt`（バニラのストラクチャーブロック）
- `.litematic`（Litematica）
- `.schem`（WorldEdit / Sponge v3）
- `.schematic`（MCEdit）
- `.bp`（Axiom）

## 3D メッシュ

- 入力 / 出力: OBJ / PLY / OFF
- 面を多角形のまま保持します。三角形化しないため、凹んだ多角形も形を変えずに変換できます。
- マテリアル、テクスチャ、UV、法線は保持しません。
- GLTF / GLB / FBX / 3MF は未対応です。

## 文書

- Excel → CSV
- CSV → Excel
- Markdown → HTML
- Markdown → EPUB
- Markdown → テキスト（見出し記号・強調・リンク・表の記法を外し、箇条書きは `- ` と番号付きのまま残す）
- テキスト → Markdown（改行コードを LF にそろえるだけで、本文は変えない）
- Excel の複数シート、数式、書式は一部失われます。Markdown の画像は出力に含まれません。Markdown → テキストでは画像の代替テキストだけが残ります。

## 制限

- TTF と OTF のアウトライン変換は行いません。
- MCEdit `.schematic` は古いブロック ID にしか対応しません。対応表にないブロックは空気になります。
- Litematica は最初のリージョンだけを読みます。
- `.nbt` にはオフセットがないため、変換するとオフセットは失われます。
- Axiom の `.bp` は、ブロックもブロックエンティティもないファイルだと復元できない場合があります。
