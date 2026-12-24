# 台引き計算機 (DaiHiki Calculator)

アニメ制作進行向けのモダンな「台引き（mm/px・必要BGサイズ）計算機」です。Rust + Dioxus 0.7 で構築されており、Web（Wasm / GitHub Pages）と Windows Desktop（単一 `.exe`）の両方を単一クレートからビルド・配布できます。

- **Web版 (GitHub Pages)**: https://melior2496.github.io/DaiHiki-Calculator/
- **Windows Desktop版**: GitHub Releases の `DaiHiki-Calculator-windows-x64.exe`

## 主な機能
- **解像度 (DPI)**: `72 / 144 / 200 / 300 dpi` プリセット + 任意入力
- **作画フレーム**: 標準100フレ（254×142.875mm / 16:9）、120フレ、4:3、シネスコ + カスタム入力
- **尺（24fps基準）**: 「秒＋コマ」と「総フレーム数」の双方向リアルタイム換算
- **引き速度**: `mm/k` と `px/k` の双方向リアルタイム換算
- **台引き方向**: 横引き / 縦引き / 斜め引き（角度指定）
- **塗り足し（マージン）**: 上下左右の個別指定（`mm` / `px` 切替・一括プリセット付き）
- **端数処理モード**: 切り上げ（BG発注デフォルト）/ 四捨五入
- **A4作画用紙 移動目安プレビュー**: スタンダード作画用紙 A4横（297×210mm・タップ穴付き）に対して、START/ENDフレーム・移動矢印・必要BG領域をリアルタイムSVG描画
- **発注用テキスト ワンクリックコピー**: ShotGrid / Slack / Teams にそのまま貼れる整形テキストを Web / Desktop 双方で安全にコピー

## アーキテクチャ
- `src/calc.rs`: UI・プラットフォーム非依存の純粋計算モジュール（将来の After Effects / ShotGrid 連携にそのまま再利用可能）
- `src/a4_preview.rs`: A4作画用紙に対する移動矢印・BG領域プレビューコンポーネント
- `src/main.rs`: Dioxus 0.7 UI（Web / Desktop 共通、`assets/style.css` をバイナリ内埋め込み）
- `.github/workflows/deploy.yml`: GitHub Pages 自動公開 + Windows 単一 `.exe` 自動ビルド・Releases 配布

## ローカル開発・テスト
```bash
# 単体テスト（12ケース）
cargo test

# 静的解析
cargo clippy --all-targets -- -D warnings

# Web 向け型チェック
cargo check --target wasm32-unknown-unknown --no-default-features --features web

# Desktop ビルド（Windows 等、WebView2/WebKit 環境）
cargo build --release --no-default-features --features desktop
```
