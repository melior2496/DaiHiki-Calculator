#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod a4_preview;
mod calc;

use dioxus::prelude::*;

use crate::a4_preview::A4Preview;
use crate::calc::{
    calculate, format_order_text, mm_to_px, px_to_mm, sec_koma_to_total_frames,
    total_frames_to_sec_koma, CalcInput, MarginUnit, Margins, PanDirection, RoundingMode,
    DPI_PRESETS, FRAME_PRESETS,
};

const APP_CSS: &str = include_str!("../assets/style.css");

fn main() {
    dioxus::launch(App);
}

/// 文字列を有限の非負 f64 としてパースする
fn parse_non_negative_f64(raw: &str) -> Result<f64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("数値を入力してください。".to_string());
    }
    let v = trimmed
        .parse::<f64>()
        .map_err(|_| format!("「{trimmed}」は有効な数値ではありません。"))?;
    if !v.is_finite() {
        return Err("有限の数値を入力してください。".to_string());
    }
    if v < 0.0 {
        return Err("0 以上の数値を入力してください。".to_string());
    }
    Ok(v)
}

/// 文字列を有限の正の f64 としてパースする
fn parse_positive_f64(raw: &str) -> Result<f64, String> {
    let v = parse_non_negative_f64(raw)?;
    if v <= 0.0 {
        return Err("0 より大きい数値を入力してください。".to_string());
    }
    Ok(v)
}

/// 文字列を非負 u32 としてパースする
fn parse_u32(raw: &str) -> Result<u32, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("整数を入力してください。".to_string());
    }
    trimmed
        .parse::<u32>()
        .map_err(|_| format!("「{trimmed}」は 0 以上の整数で入力してください。"))
}

/// JS の文字列リテラルとして安全にエスケープする（Web / Desktop 共通）
fn escape_js_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

fn format_clean(v: f64, decimals: usize) -> String {
    let formatted = format!("{v:.decimals$}");
    if formatted.contains('.') {
        let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
        trimmed.to_string()
    } else {
        formatted
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DirectionMode {
    Horizontal,
    Vertical,
    Diagonal,
}

#[component]
fn App() -> Element {
    // 入力状態（すべて文字列で保持し、誤入力でもクラッシュせずバリデーション表示する）
    let mut dpi_str = use_signal(|| "144".to_string());
    let mut frame_preset_id = use_signal(|| "100f_16_9".to_string());
    let mut frame_w_str = use_signal(|| "254".to_string());
    let mut frame_h_str = use_signal(|| "142.875".to_string());

    // 尺（秒＋コマ ⇔ 総フレーム数 双方向）
    let mut sec_str = use_signal(|| "3".to_string());
    let mut koma_str = use_signal(|| "12".to_string());
    let mut total_frames_str = use_signal(|| "84".to_string());

    // 引き速度（mm/k ⇔ px/k 双方向）
    let mut speed_mm_str = use_signal(|| "2".to_string());
    let mut speed_px_str = use_signal(|| format_clean(mm_to_px(2.0, 144.0).unwrap_or(0.0), 2));

    // 引き方向
    let mut dir_mode = use_signal(|| DirectionMode::Horizontal);
    let mut angle_str = use_signal(|| "30".to_string());

    // 塗り足し（上下左右）
    let mut margin_unit = use_signal(|| MarginUnit::Mm);
    let mut margin_top_str = use_signal(|| "10".to_string());
    let mut margin_bottom_str = use_signal(|| "10".to_string());
    let mut margin_left_str = use_signal(|| "10".to_string());
    let mut margin_right_str = use_signal(|| "10".to_string());

    // 端数処理モード
    let mut rounding_mode = use_signal(|| RoundingMode::Ceil);

    // コピー通知状態
    let mut copy_status = use_signal(|| None::<bool>);

    // リアルタイムパース & バリデーション
    let mut errors: Vec<String> = Vec::new();

    let parsed_dpi = match parse_positive_f64(&dpi_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("解像度(DPI): {e}"));
            None
        }
    };
    let parsed_fw = match parse_positive_f64(&frame_w_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("フレーム幅(mm): {e}"));
            None
        }
    };
    let parsed_fh = match parse_positive_f64(&frame_h_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("フレーム高さ(mm): {e}"));
            None
        }
    };
    let parsed_frames = match parse_u32(&total_frames_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("総フレーム数: {e}"));
            None
        }
    };
    let parsed_speed_mm = match parse_non_negative_f64(&speed_mm_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("引き速度(mm/k): {e}"));
            None
        }
    };
    let parsed_angle = if *dir_mode.read() == DirectionMode::Diagonal {
        match parse_non_negative_f64(&angle_str.read()) {
            Ok(v) if v <= 90.0 => Some(v),
            Ok(_) => {
                errors.push("斜め引き角度: 0°〜90° の範囲で入力してください。".to_string());
                None
            }
            Err(e) => {
                errors.push(format!("斜め引き角度: {e}"));
                None
            }
        }
    } else {
        Some(0.0)
    };
    let parsed_mt = match parse_non_negative_f64(&margin_top_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("塗り足し(上): {e}"));
            None
        }
    };
    let parsed_mb = match parse_non_negative_f64(&margin_bottom_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("塗り足し(下): {e}"));
            None
        }
    };
    let parsed_ml = match parse_non_negative_f64(&margin_left_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("塗り足し(左): {e}"));
            None
        }
    };
    let parsed_mr = match parse_non_negative_f64(&margin_right_str.read()) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("塗り足し(右): {e}"));
            None
        }
    };

    let calc_bundle = if errors.is_empty() {
        let direction = match *dir_mode.read() {
            DirectionMode::Horizontal => PanDirection::Horizontal,
            DirectionMode::Vertical => PanDirection::Vertical,
            DirectionMode::Diagonal => PanDirection::Diagonal {
                angle_deg: parsed_angle.unwrap_or(0.0),
            },
        };
        let input = CalcInput {
            dpi: parsed_dpi.unwrap_or(144.0),
            frame_width_mm: parsed_fw.unwrap_or(254.0),
            frame_height_mm: parsed_fh.unwrap_or(142.875),
            total_frames: parsed_frames.unwrap_or(0),
            speed_mm_per_frame: parsed_speed_mm.unwrap_or(0.0),
            direction,
            margins: Margins {
                top: parsed_mt.unwrap_or(0.0),
                bottom: parsed_mb.unwrap_or(0.0),
                left: parsed_ml.unwrap_or(0.0),
                right: parsed_mr.unwrap_or(0.0),
                unit: *margin_unit.read(),
            },
            rounding: *rounding_mode.read(),
        };
        match calculate(&input) {
            Ok(res) => Some((input, res)),
            Err(err) => {
                errors.push(err.to_string());
                None
            }
        }
    } else {
        None
    };

    let order_text = calc_bundle
        .as_ref()
        .map(|(input, res)| format_order_text(input, res))
        .unwrap_or_default();

    let current_unit_str = match *margin_unit.read() {
        MarginUnit::Mm => "mm",
        MarginUnit::Px => "px",
    };

    rsx! {
        style { {APP_CSS} }
        div { class: "app-shell",
            header { class: "app-header",
                div { class: "app-title-group",
                    h1 {
                        "台引き計算機"
                        span { class: "title-badge", "DaiHiki Calculator" }
                    }
                    p { class: "app-subtitle", "アニメ制作進行向け mm / px ・ 必要BGサイズ ・ A4移動目安 リアルタイム計算" }
                }
                span { class: "header-meta", "24fps 基準 / 1inch = 25.4mm" }
            }

            div { class: "main-grid",
                // 左カラム：入力フォーム
                div { class: "column-stack",
                    // 1. 解像度 & フレームサイズ
                    section { class: "card",
                        h2 { class: "card-title", "1. 解像度・作画フレーム" }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "解像度 (DPI)" }
                            }
                            div { class: "preset-row",
                                for preset_dpi in DPI_PRESETS.iter().copied() {
                                    {
                                        let is_active = parsed_dpi
                                            .map(|d| (d - preset_dpi).abs() < 1e-6)
                                            .unwrap_or(false);
                                        let cls = if is_active { "chip-btn active" } else { "chip-btn" };
                                        rsx! {
                                            button {
                                                r#type: "button",
                                                class: "{cls}",
                                                onclick: move |_| {
                                                    dpi_str.set(format_clean(preset_dpi, 0));
                                                    if let Ok(mm) = parse_non_negative_f64(&speed_mm_str.read()) {
                                                        if let Ok(px) = mm_to_px(mm, preset_dpi) {
                                                            speed_px_str.set(format_clean(px, 2));
                                                        }
                                                    }
                                                },
                                                "{preset_dpi:.0} dpi"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "input-with-unit",
                                input {
                                    r#type: "text",
                                    inputmode: "decimal",
                                    value: "{dpi_str}",
                                    placeholder: "例: 144",
                                    oninput: move |evt| {
                                        let val = evt.value();
                                        dpi_str.set(val.clone());
                                        if let (Ok(d), Ok(mm)) = (parse_positive_f64(&val), parse_non_negative_f64(&speed_mm_str.read())) {
                                            if let Ok(px) = mm_to_px(mm, d) {
                                                speed_px_str.set(format_clean(px, 2));
                                            }
                                        }
                                    }
                                }
                                span { class: "unit-tag", "dpi" }
                            }
                        }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "作画フレームサイズ" }
                            }
                            div { class: "preset-row",
                                for preset in FRAME_PRESETS.iter() {
                                    {
                                        let pid = preset.id;
                                        let pw = preset.width_mm;
                                        let ph = preset.height_mm;
                                        let cls = if *frame_preset_id.read() == pid {
                                            "chip-btn active"
                                        } else {
                                            "chip-btn"
                                        };
                                        rsx! {
                                            button {
                                                r#type: "button",
                                                class: "{cls}",
                                                onclick: move |_| {
                                                    frame_preset_id.set(pid.to_string());
                                                    frame_w_str.set(format_clean(pw, 3));
                                                    frame_h_str.set(format_clean(ph, 3));
                                                },
                                                "{preset.label}"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "input-row",
                                div { class: "input-box",
                                    label { "フレーム幅" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{frame_w_str}",
                                            oninput: move |evt| {
                                                frame_preset_id.set("custom".to_string());
                                                frame_w_str.set(evt.value());
                                            }
                                        }
                                        span { class: "unit-tag", "mm" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "フレーム高さ" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{frame_h_str}",
                                            oninput: move |evt| {
                                                frame_preset_id.set("custom".to_string());
                                                frame_h_str.set(evt.value());
                                            }
                                        }
                                        span { class: "unit-tag", "mm" }
                                    }
                                }
                            }
                        }
                    }

                    // 2. 尺 & 引き速度・方向
                    section { class: "card",
                        h2 { class: "card-title", "2. 尺・引き速度・方向" }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "尺（秒＋コマ ⇔ 総フレーム数 / 24fps）" }
                            }
                            div { class: "input-row-3",
                                div { class: "input-box",
                                    label { "秒" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "numeric",
                                            value: "{sec_str}",
                                            oninput: move |evt| {
                                                let val = evt.value();
                                                sec_str.set(val.clone());
                                                if let (Ok(s), Ok(k)) = (parse_u32(&val), parse_u32(&koma_str.read())) {
                                                    if let Ok(total) = sec_koma_to_total_frames(s, k) {
                                                        total_frames_str.set(total.to_string());
                                                    }
                                                }
                                            }
                                        }
                                        span { class: "unit-tag", "秒" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "コマ" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "numeric",
                                            value: "{koma_str}",
                                            oninput: move |evt| {
                                                let val = evt.value();
                                                koma_str.set(val.clone());
                                                if let (Ok(s), Ok(k)) = (parse_u32(&sec_str.read()), parse_u32(&val)) {
                                                    if let Ok(total) = sec_koma_to_total_frames(s, k) {
                                                        total_frames_str.set(total.to_string());
                                                    }
                                                }
                                            }
                                        }
                                        span { class: "unit-tag", "k" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "総フレーム数" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "numeric",
                                            value: "{total_frames_str}",
                                            oninput: move |evt| {
                                                let val = evt.value();
                                                total_frames_str.set(val.clone());
                                                if let Ok(total) = parse_u32(&val) {
                                                    let (s, k) = total_frames_to_sec_koma(total);
                                                    sec_str.set(s.to_string());
                                                    koma_str.set(k.to_string());
                                                }
                                            }
                                        }
                                        span { class: "unit-tag", "k" }
                                    }
                                }
                            }
                        }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "引き速度（mm/k ⇔ px/k 即時換算）" }
                            }
                            div { class: "input-row",
                                div { class: "input-box",
                                    label { "速度 (mm/k)" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{speed_mm_str}",
                                            oninput: move |evt| {
                                                let val = evt.value();
                                                speed_mm_str.set(val.clone());
                                                if let (Ok(mm), Ok(dpi)) = (parse_non_negative_f64(&val), parse_positive_f64(&dpi_str.read())) {
                                                    if let Ok(px) = mm_to_px(mm, dpi) {
                                                        speed_px_str.set(format_clean(px, 2));
                                                    }
                                                }
                                            }
                                        }
                                        span { class: "unit-tag", "mm/k" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "速度 (px/k)" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{speed_px_str}",
                                            oninput: move |evt| {
                                                let val = evt.value();
                                                speed_px_str.set(val.clone());
                                                if let (Ok(px), Ok(dpi)) = (parse_non_negative_f64(&val), parse_positive_f64(&dpi_str.read())) {
                                                    if let Ok(mm) = px_to_mm(px, dpi) {
                                                        speed_mm_str.set(format_clean(mm, 3));
                                                    }
                                                }
                                            }
                                        }
                                        span { class: "unit-tag", "px/k" }
                                    }
                                }
                            }
                        }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "台引き方向" }
                            }
                            div { class: "preset-row",
                                button {
                                    r#type: "button",
                                    class: if *dir_mode.read() == DirectionMode::Horizontal { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| dir_mode.set(DirectionMode::Horizontal),
                                    "横引き（左右）"
                                }
                                button {
                                    r#type: "button",
                                    class: if *dir_mode.read() == DirectionMode::Vertical { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| dir_mode.set(DirectionMode::Vertical),
                                    "縦引き（上下）"
                                }
                                button {
                                    r#type: "button",
                                    class: if *dir_mode.read() == DirectionMode::Diagonal { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| dir_mode.set(DirectionMode::Diagonal),
                                    "斜め引き（角度指定）"
                                }
                            }
                            if *dir_mode.read() == DirectionMode::Diagonal {
                                div { class: "input-box",
                                    label { "移動角度（水平=0° / 垂直=90°）" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{angle_str}",
                                            oninput: move |evt| angle_str.set(evt.value()),
                                        }
                                        span { class: "unit-tag", "°" }
                                    }
                                }
                            }
                        }
                    }

                    // 3. 塗り足し & 端数処理
                    section { class: "card",
                        h2 { class: "card-title", "3. 塗り足し（マージン）・端数処理" }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "塗り足し単位 & クイック設定" }
                            }
                            div { class: "preset-row",
                                button {
                                    r#type: "button",
                                    class: if *margin_unit.read() == MarginUnit::Mm { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| margin_unit.set(MarginUnit::Mm),
                                    "mm 指定"
                                }
                                button {
                                    r#type: "button",
                                    class: if *margin_unit.read() == MarginUnit::Px { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| margin_unit.set(MarginUnit::Px),
                                    "px 指定"
                                }
                                button {
                                    r#type: "button",
                                    class: "chip-btn",
                                    onclick: move |_| {
                                        margin_top_str.set("0".to_string());
                                        margin_bottom_str.set("0".to_string());
                                        margin_left_str.set("0".to_string());
                                        margin_right_str.set("0".to_string());
                                    },
                                    "一括 0"
                                }
                                button {
                                    r#type: "button",
                                    class: "chip-btn",
                                    onclick: move |_| {
                                        let v = if *margin_unit.read() == MarginUnit::Mm { "10" } else { "50" };
                                        margin_top_str.set(v.to_string());
                                        margin_bottom_str.set(v.to_string());
                                        margin_left_str.set(v.to_string());
                                        margin_right_str.set(v.to_string());
                                    },
                                    "標準余白"
                                }
                            }
                            div { class: "input-row-4",
                                div { class: "input-box",
                                    label { "上" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{margin_top_str}",
                                            oninput: move |evt| margin_top_str.set(evt.value()),
                                        }
                                        span { class: "unit-tag", "{current_unit_str}" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "下" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{margin_bottom_str}",
                                            oninput: move |evt| margin_bottom_str.set(evt.value()),
                                        }
                                        span { class: "unit-tag", "{current_unit_str}" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "左" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{margin_left_str}",
                                            oninput: move |evt| margin_left_str.set(evt.value()),
                                        }
                                        span { class: "unit-tag", "{current_unit_str}" }
                                    }
                                }
                                div { class: "input-box",
                                    label { "右" }
                                    div { class: "input-with-unit",
                                        input {
                                            r#type: "text",
                                            inputmode: "decimal",
                                            value: "{margin_right_str}",
                                            oninput: move |evt| margin_right_str.set(evt.value()),
                                        }
                                        span { class: "unit-tag", "{current_unit_str}" }
                                    }
                                }
                            }
                        }

                        div { class: "field-group",
                            div { class: "field-label",
                                span { "端数処理モード (px 換算時)" }
                            }
                            div { class: "preset-row",
                                button {
                                    r#type: "button",
                                    class: if *rounding_mode.read() == RoundingMode::Ceil { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| rounding_mode.set(RoundingMode::Ceil),
                                    "切り上げ（BG発注デフォルト）"
                                }
                                button {
                                    r#type: "button",
                                    class: if *rounding_mode.read() == RoundingMode::Round { "chip-btn active" } else { "chip-btn" },
                                    onclick: move |_| rounding_mode.set(RoundingMode::Round),
                                    "四捨五入"
                                }
                            }
                        }
                    }
                }

                // 右カラム：計算結果・A4移動矢印プレビュー・発注用テキスト
                div { class: "column-stack",
                    if !errors.is_empty() {
                        div { class: "validation-banner",
                            strong { "入力値を確認してください" }
                            for err in errors.iter() {
                                span { "・{err}" }
                            }
                        }
                    }

                    if let Some((_, res)) = calc_bundle {
                        // 計算結果サマリー
                        section { class: "card",
                            h2 { class: "card-title", "計算結果" }
                            div { class: "result-hero-grid",
                                div { class: "stat-tile highlight",
                                    div { class: "stat-label", "必要BGサイズ（塗り足し込み）" }
                                    div { class: "stat-primary", "{res.bg_width_px} × {res.bg_height_px} px" }
                                    div { class: "stat-secondary", "{res.bg_width_mm:.2} × {res.bg_height_mm:.2} mm" }
                                }
                                div { class: "stat-tile",
                                    div { class: "stat-label", "総移動距離" }
                                    div { class: "stat-primary", "{res.travel_total_mm:.2} mm" }
                                    div { class: "stat-secondary", "{res.travel_total_px} px" }
                                }
                            }
                            div { class: "stat-subgrid",
                                div { class: "mini-stat",
                                    span { "作画フレーム (px)" }
                                    strong { "{res.frame_width_px} × {res.frame_height_px} px" }
                                }
                                div { class: "mini-stat",
                                    span { "X / Y 移動量 (mm)" }
                                    strong { "{res.travel_x_mm:.1} / {res.travel_y_mm:.1} mm" }
                                }
                                div { class: "mini-stat",
                                    span { "引き速度 (px/k)" }
                                    strong { "{res.speed_px_per_frame:.2} px/k" }
                                }
                            }
                        }

                        // A4作画用紙に対する移動目安（矢印付きSVG）
                        A4Preview { result: res }

                        // 発注用テキスト＆ワンクリックコピー
                        section { class: "card",
                            div { class: "card-header-row",
                                div {
                                    h2 { class: "card-title", "発注用テキスト（ShotGrid / Slack / Teams）" }
                                    p { class: "card-subtitle", "そのまま貼り付けて背景発注・撮影指示に使えます" }
                                }
                                button {
                                    r#type: "button",
                                    class: if *copy_status.read() == Some(true) {
                                        "copy-btn copied"
                                    } else {
                                        "copy-btn"
                                    },
                                    onclick: {
                                        let text_to_copy = order_text.clone();
                                        move |_| {
                                            let escaped = escape_js_string(&text_to_copy);
                                            let script = format!(
                                                r#"
                                                (async () => {{
                                                    const text = "{escaped}";
                                                    try {{
                                                        if (navigator.clipboard && navigator.clipboard.writeText) {{
                                                            await navigator.clipboard.writeText(text);
                                                            return true;
                                                        }}
                                                    }} catch (_) {{}}
                                                    try {{
                                                        const ta = document.createElement("textarea");
                                                        ta.value = text;
                                                        ta.style.position = "fixed";
                                                        ta.style.opacity = "0";
                                                        document.body.appendChild(ta);
                                                        ta.focus();
                                                        ta.select();
                                                        const ok = document.execCommand("copy");
                                                        document.body.removeChild(ta);
                                                        return ok;
                                                    }} catch (_) {{
                                                        return false;
                                                    }}
                                                }})()
                                                "#
                                            );
                                            spawn(async move {
                                                let ok = document::eval(&script).await.is_ok();
                                                copy_status.set(Some(ok));
                                            });
                                        }
                                    },
                                    if *copy_status.read() == Some(true) {
                                        "コピーしました ✓"
                                    } else {
                                        "ワンクリックコピー"
                                    }
                                }
                            }
                            pre { class: "order-preview", "{order_text}" }
                        }
                    }
                }
            }
        }
    }
}
