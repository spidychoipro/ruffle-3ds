# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

これは Nintendo 3DS 向けのネイティブフロントエンドを試すための [Ruffle](https://github.com/ruffle-rs/ruffle) フォークです。公式リリースではありません。バグ報告や要望は [Issues](https://github.com/spidychoipro/ruffle-3ds/issues) へお願いします。

## 現在の状況

**コア統合のマイルストーン**であり、まだプレイ可能な移植ではありません。

コンパイルで確認したこと:

- `ruffle_3ds.3dsx` は `cargo-3ds` でクロスコンパイルできます。
- ホスト側の `cargo check` と `cargo fmt --check` が通ります。

コードには実装済みですが、まだ実機やエミュレーターで実行していないこと:

- 下画面にホームブリューランチャーを参考にしたテキストタイル一覧、上画面にファイル情報を表示して、`sdmc:/3ds/ruffle/` の `.swf` を選べます。
- ファイルを選ぶと SD カードから読み込み、`ruffle_core` で解析して null バックエンドのプレイヤーを作り、フレームを進めます。ループ時間とアプリケーションメモリを上画面に表示します。
- パーサー、タイムライン、ActionScript、バックエンド抽象化は upstream のコードを再利用しています。

まだ動かないもの:

- SWF は画面に表示されません。レンダラーが `NullRenderer` で、描画コマンドを破棄します。
- 音声、動画デコード、保存、ネットワーク、Stage3D、フィルター、PixelBender は未対応です。
- Citro3D はまだありません。現在リンクしているのは `libctru` のみです。
- ビルド成功をもって実機・エミュレーターでの動作を主張しません。
- 任意の Flash ゲームが動くとは保証しません。AVM2 を機能フラグで無効化することはできません。

最初の対象は New 3DS / New 2DS XL です。旧型機は最初のレンダラー段階では優先度が低いです。

## インストールと実行

SD カードに次のフォルダーを作成します。

```text
sdmc:/3ds/ruffle/
```

自分の `.swf` をコピーします。小さなオリジナル状態ファイルが欲しい場合は次を実行します。

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

生成された `frontend-3ds/fixtures/tiny.swf` を `sdmc:/3ds/ruffle/` にコピーします。ネットワーク経由の転送は次のコマンドです。

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

操作:

- 十字キー / サークルパッド: 選択を移動
- A: 選択した SWF を実行
- B / L: 前のページ、実行中は一覧へ戻る
- R: 次のページ
- X: 一覧を再読み込み
- START: 終了

## ビルド

3DS ターゲットは Tier 3 なので、nightly Rust と `build-std` が必要です。Ruffle 本体は upstream の安定版方針に従います。

必要なもの:

- devkitPro の `devkitARM`, `libctru`, `3dslink`, `3dsxtool`, `smdhtool`
- `rustfmt` を含む nightly Rust
- `cargo-3ds`
- Java (`ruffle_core` が AVM1/AVM2 の player global をビルドするため)

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Windows ではビルド前に環境を設定します。

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Linux/macOS はインストール先に合わせて `DEVKITPRO`, `DEVKITARM` を設定します。

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

ビルド:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

出力は `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx` です。devkitPro なしでホスト側チェックだけを行う場合は次を使います。

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## ライセンス

Ruffle は Apache-2.0 または MIT のデュアルライセンスです。`frontend-3ds/vendored/ctru-sys` は rust3ds/ctru-rs のコードで、zlib ライセンスのままです。詳細は [LICENSE.md](../LICENSE.md) を参照してください。
