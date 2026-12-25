# AGENTS.md — DaiHiki Calculator

このドキュメントは、AI エージェント（Gemini / Codex / Copilot 等）および開発者が、セッションや VM がリセットされても一貫した方針で本リポジトリを開発・保守するためのガイドラインです。

## プロジェクト概要
アニメ制作進行向けの「台引き（mm/px・必要BGサイズ）計算機」。Rust + Dioxus 0.7 の単一クレートから **Web（GitHub Pages / Wasm）** と **Windows Desktop（単一 `.exe`）** の両方をビルド・配布します。

- **リポジトリ**: `melior2496/DaiHiki-Calculator`（ブランチ: `main`）
- **Web 版公開 URL**: `https://melior2496.github.io/DaiHiki-Calculator/`
- **Windows 版配布**: GitHub Releases (`latest` タグ / `DaiHiki-Calculator-windows-x64.exe`)

## アーキテクチャと設計ルール
- **`src/calc.rs`（純粋計算ロジック）**:
  - UI・Dioxus・プラットフォーム依存コードを一切入れないこと（将来の After Effects / ShotGrid 連携ライブラリとしてそのまま再利用する前提）。
  - 24fps 基準（1秒 = 24コマ）、`1 inch = 25.4 mm`（`px = mm / 25.4 * dpi`）、スタンダード作画用紙 A4横（`297 × 210 mm`）を基準定数とする。
  - 端数切り上げ（`RoundingMode::Ceil`）では浮動小数点誤差による意図しない +1px を防ぐ許容誤差（`1e-9`）を維持すること。
  - 0・負数・NaN・Inf・極端な大数値でパニックせず `CalcError` を返すこと。
- **`src/a4_preview.rs`（A4 移動目安プレビュー）**:
  - A4 横（297×210mm・タップ穴付き）に対する START/END フレーム・移動矢印・塗り足し込み必要 BG 領域を SVG で動的にスケーリング描画する。
- **`src/main.rs` & `assets/style.css`（UI 層）**:
  - `assets/style.css` は `include_str!("../assets/style.css")` でバイナリ内に埋め込む（Windows 単一 `.exe` で外部アセットを不要にし、GitHub Pages での CSS 404 も防ぐため）。
  - クリップボードコピーは Web / Desktop（WebView2）双方で動作するよう `document::eval` + Clipboard API / `execCommand('copy')` フォールバックを維持する。
  - Windows リリースビルドでコンソール窓を出さない `#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]` を `src/main.rs` 先頭に維持する。

## 絶対に踏まないこと（既知のハマりどころ）
1. **`Dioxus.toml` の `base_path` は大文字・小文字を厳守**:
   - 必ず `base_path = "DaiHiki-Calculator"` とする。小文字化や削除をすると GitHub Pages でアセットが 404 になり真っ白になる。
2. **`Cargo.toml` の `[profile.release]` に `strip = true` を入れない**:
   - `strip = true` を有効にすると `dx bundle --platform web --release` 時に Wasm のカスタムセクション（`wasm-bindgen` / `manganis` 用）が削られ、Web ビルドが失敗する。
3. **`.github/workflows/` の編集権限**:
   - GitHub MCP Server 経由の OAuth トークンは `workflow` スコープを持たないため、`.github/workflows/deploy.yml` への API 書き込みは `403 Forbidden` になる。ワークフロー変更は GitHub Web UI またはローカルの `git push` で行うこと。
4. **Linux サンドボックスでの Desktop ビルド**:
   - `pkg-config` / `glib-2.0` / `webkit2gtk` がない Linux 環境では `--features desktop` のフルビルドは通らない。ローカル検証はテスト・clippy・`wasm32-unknown-unknown` を優先し、Desktop ビルドは GitHub Actions の `windows-latest` で確認する。

## 変更前の必須チェックコマンド
コードを変更したら、Push 前に以下をすべて通すこと（警告ゼロ）。

```bash
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo check --target wasm32-unknown-unknown --no-default-features --features web
cargo clippy --target wasm32-unknown-unknown --no-default-features --features web -- -D warnings
```

## セキュリティ
- PAT・API キー・認証情報などのシークレットは絶対にリポジトリや本ファイルへ記載しないこと。
