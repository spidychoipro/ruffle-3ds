# Ruffle 3DS

Nintendo 3DS で Flash（`.swf`）ファイルを再生する、非公式で実験的な [Ruffle](https://github.com/ruffle-rs/ruffle) のフォークです。オリジナルの SWF を SD カード上のフォルダに入れて実行するだけで、ゲームごとの変換や調整は不要です。目標は**汎用 Flash プレイヤー**であり、修正は個別のゲームへのパッチではなく、Flash の機能（描画、入力、ストレージ）のレベルで行います。

> **ステータス：初期段階で実験的です。** 動作する SWF もありますが、まだ正しく動作しないものが多くあります。最近マージされた修正は**実機で検証されていません**。[既知の問題](#既知の問題)を参照してください。エミュレータ（Azahar）での結果は実機での検証にはなりません。

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## インストール

### CIA（ホームメニュー、FBI の QR 経由）

公開されている最新のテストビルドは [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test) です。FBI で **Remote Install → Scan QR Code** を選び、リリースページの QR 画像をスキャンするか、`ruffle_3ds.cia` をダウンロードして手動でインストールしてください。

注意：このリリースは、その後にマージされたランチャーの滑らかさや GPU パスに関する修正より前のものです。QR 付きの新しいリリースは準備されていますが、まだ公開されていません。それまでは、最新のコードを使うために[ソースからビルド](#ビルド)してください。

### 3DSX（Homebrew Launcher）

同じリリースから `ruffle_3ds.3dsx` をダウンロード（またはビルド）し、`sdmc:/3ds/` にコピーして、Homebrew Launcher から起動してください。ネットワーク経由で送信することもできます。

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## 使い方

SD カードに次のフォルダを作成し、自分の `.swf` ファイルをコピーしてください。

```text
sdmc:/3ds/ruffle/
```

アプリを起動し、一覧からファイルを選んで **A** を押すと実行されます。ステージはアスペクト比を保ったまま 400x240 の上画面に合わせて拡大縮小されます（引き伸ばさず、レターボックス表示）。韓国語と英語のゲームの両方が対象です。埋め込みフォントのテキストは描画されますが、デバイスフォントに依存する動的テキストはまだ表示されない場合があります（[#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)）。

### 実機で起動しない場合：`software` ワークアラウンド

実機の 3DS でアプリが起動しない、または何も表示されない場合は、`sdmc:/3ds/ruffle/` の中に `software` という名前の空のファイル（またはフォルダ）を作成してください。

```text
sdmc:/3ds/ruffle/software
```

これにより CPU ソフトウェアレンダラーが強制され、GPU（Citro3D）の初期化がスキップされます。これは修正ではなくワークアラウンドです。ソフトウェア描画は遅く、ビットマップにはニアレストネイバーサンプリングが使われるため、拡大縮小された画像は粗く見えます。実機で GPU パスが失敗する問題は [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) で追跡されています。修正はマージされていますが**まだ実機で検証されていない**ため、最新のビルドが `software` ファイルなしで動作するかどうかを報告し、あれば `gpu_trace.log` も添付してください。

同じフォルダにあるその他の開発者用フラグファイル：`dev`（開発者モード、`auto` を有効化）、`diag`（フレームバッファのテストパターン）、`capture`（フレームバッファの PPM を書き出す）。ログは `run.log` に出力されます。

### 操作方法

ファイルブラウザ：

| 入力 | 動作 |
|---|---|
| 十字キー | 選択 |
| A | フォルダを開く / SWF を実行 |
| B | 親フォルダ |
| L / R | 前のページ / 次のページ |
| X | 更新 |
| START | 終了 |

ゲーム中：

| 3DS の入力 | Flash の入力 |
|---|---|
| 十字キー / スライドパッド | 矢印キー |
| A | Enter |
| B | Escape |
| X | X キー |
| Y | Y キー |
| L | Shift |
| R | Control |
| タッチ（下画面） | マウス移動 / クリック |
| L + R | マウスクリック |
| SELECT + START | ファイル一覧に戻る |

Space、Z、WASD は**まだ割り当てられていない**（[#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)）ため、それらを必要とするゲーム（または WASD と矢印キーの同時入力）はまだまともにプレイできません。

## 既知の問題

確認済みの事実を推測と分けて記載しています。詳細と根拠は各 issue にあります。

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) GPU（Citro3D）パスが実機で失敗し、`software` ファイルのワークアラウンドが必要です。修正はマージ済みで、実機での検証待ちです。
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) オフスクリーンのビットマップキャッシュ基盤（`render_offscreen`/`BitmapData`）がなく、フィルターやビットマップを多用するゲームがそれに依存しています。
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) フィルター（Blur/Glow など）は近似されるか無視されます。フィルターを多用するゲームは表示が崩れたり、動作が遅くなったりすることがあります。
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) 一部の SWF は音だけが鳴り、白い画面が表示されます。
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) 一部の SWF は読み込み直後に本体をフリーズさせます。
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) スプライトが上下反転して表示されることがあります。
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) グラデーションは頂点カラーによる近似であり、放射状／繰り返しのグラデーションは正確ではありません。
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) デバイスフォントが登録されておらず、動的な韓国語／英語テキストが表示されない場合があります。
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Space/Z/WASD 入力が割り当てられておらず、二軸入力（WASD + 矢印キー）にもまだ対応していません。
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) 外部ファイル、SharedObject のセーブ、ネットワークバックエンドが接続されていません。
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) AVM2 の動的読み込み（`loadBytes`）とネットワーク／プロジェクター依存関係には、適切な失敗処理が必要です。
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask と Blend モードが不完全です。

元の品質での対応を目標としていないもの：重い AS3/Stage3D/動画/ネットワークコンテンツ、初代 3DS で複雑なベクターシーンを 60 fps で描画すること、1024x1024 を超える単一テクスチャ、すべてのブレンド／フィルターに対するピクセル単位で正確な対応。ネイティブの 3DS 移植なら滑らかに動作するような重いゲームは、頭ごなしに退けるのではなく、最適化の対象です。

## ビルド

3DS ターゲットは Tier 3 であり、`build-std` を使う nightly Rust ツールチェーンが必要です。Ruffle のその他の部分は引き続き上流の stable Rust ポリシーに従います。

要件：

- `devkitARM`、`libctru`、`3dslink`、`3dsxtool`、`smdhtool` を含む devkitPro
- `rustfmt` を含む Rust nightly
- `cargo-3ds`
- `ruffle_core` が AVM1 と AVM2 の両方のプレイヤーグローバルをビルドするため、`PATH` 上の Java
- フィクスチャ SWF を再生成する場合のみ Python 3

Rust 側をインストールします。

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Windows では、ビルド前にシェルに devkitPro のパスを設定してください。

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Linux または macOS では、devkitPro のインストール先のパスを使ってください。例えば次のとおりです。

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

3DSX をビルドします。

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

出力：`target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`。

Windows では、リポジトリのルートから CIA をビルドしてパッケージ化します（バナー/SMDH も再生成されます）。

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

出力：`target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`。

devkitPro を必要としない、ホスト側のチェックも利用できます。

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Azahar エミュレータ

Azahar はこのフォークで使われる唯一のエミュレータです。Windows では、その仮想 SD カードはデフォルトで `%APPDATA%\Azahar\sdmc` です。ビルドをそこにコピーし、`.3dsx` を直接開いてください。Azahar のログに `3dsx` の警告が出るのは想定内です。エミュレータの速度や描画は、実機での動作を証明するものではありません。

### Windows の `ctru-sys` パッチ

`ctru-sys` 0.5.0 は、devkitPro のパスに Windows のバックスラッシュが含まれていると、空の bindgen バインディングを生成します。このフォークはそれを `frontend-3ds/vendored/ctru-sys` にローカルでパッチし、ルートの `Cargo.toml` の `[patch."https://github.com/rust3ds/ctru-rs"]` を通じて適用します。vendored コピーはソースのみで、上流の zlib 通知を含み、Citro3D のコードは含んでいません。

## ドキュメント

- [フロントエンド README](../frontend-3ds/README.md) — 実装の詳細、診断、検証メモ
- [Flash 構造メモ（韓国語）](../frontend-3ds/docs/flash-structure-ko.md) — SWF タグ、AVM1/AVM2、描画パイプライン、オフスクリーンキャッシュ、およびそれらが 3DS の制約にどう対応するか

## リポジトリ構成

- `frontend-3ds` - ネイティブ 3DS フロントエンド、SD カードブラウザ、描画バックエンド、vendored `ctru-sys` パッチ
- `core` - 上流 Ruffle のコア、パーサー、タイムライン、ActionScript、プレイヤーの状態
- `render` - 上流の描画トレイトと null バックエンド
- `video` - 上流の動画トレイトと null バックエンド
- `swf` - 上流の SWF パーサー
- `docs` - 翻訳されたクイックスタート README

このリポジトリの大部分は上流の Ruffle であり、フォーク独自の作業は `frontend-3ds` にあります。共有コードには上流のドキュメントが引き続き適用されます：[CONTRIBUTING.md](../CONTRIBUTING.md)、[LICENSE.md](../LICENSE.md)、[Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki)。

## コントリビューション

バグ報告と要望は [Issues タブ](https://github.com/spidychoipro/ruffle-3ds/issues) へお願いします。3DS のモデル（初代/New）、ファームウェア、ビルドのコミットまたはリリースタグ、`software` ワークアラウンドを使ったかどうか、SWF の名前／入手元、期待していた動作を含めてください。可能であれば `run.log` / `gpu_trace.log` を添付してください。

修正は個別のゲームではなく、汎用的な Flash 機能を対象とすべきです。ゲームが壊れる場合、有用な報告とは、それがどの Flash 機能（マスク、フィルター、BitmapData、入力キー、ストレージ）を使っているかであり、それにより、その機能を使うすべてのゲームに対してプレイヤーを修正できます。

このフォークは上流の [AI ツールポリシー](../CONTRIBUTING.md#ai-tool-use-policy) に従います。LLM の支援を受けたパッチにはその旨を明示しなければならず、未検証のコードを投げ込むことはできません。

## ライセンス

Ruffle は、選択により Apache-2.0 または MIT のデュアルライセンスです。vendored `ctru-sys` パッチは rust3ds/ctru-rs 由来であり、その zlib ライセンスのままです。サードパーティに関する情報の全文は [LICENSE.md](../LICENSE.md) を参照してください。
