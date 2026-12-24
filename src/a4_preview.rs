//! スタンダード作画用紙 A4（297×210mm）に対する移動距離と必要BGサイズの視覚的プレビュー。

use dioxus::prelude::*;

use crate::calc::{CalcResult, A4_PAPER_HEIGHT_MM, A4_PAPER_WIDTH_MM};

#[derive(Props, Clone, PartialEq)]
pub struct A4PreviewProps {
    pub result: CalcResult,
}

#[component]
pub fn A4Preview(props: A4PreviewProps) -> Element {
    let res = props.result;

    // A4用紙 (0, 0) .. (297, 210) を基準座標系(mm)として配置する。
    // 開始フレーム(START)はA4用紙の中央に配置。
    let start_x = (A4_PAPER_WIDTH_MM - res.frame_width_mm) / 2.0;
    let start_y = (A4_PAPER_HEIGHT_MM - res.frame_height_mm) / 2.0;

    // 終了フレーム(END)は開始フレームから (travel_x, travel_y) だけ移動（横は右方向、縦は下方向）。
    let end_x = start_x + res.travel_x_mm;
    let end_y = start_y + res.travel_y_mm;

    // 必要BG領域（塗り足し込み）
    let bg_x = start_x.min(end_x) - res.margin_left_mm;
    let bg_y = start_y.min(end_y) - res.margin_top_mm;
    let bg_w = res.bg_width_mm;
    let bg_h = res.bg_height_mm;

    // 全体が収まるバウンディングボックスを計算（A4用紙 + BG領域 + 余白）
    let min_x = 0.0_f64.min(bg_x).min(start_x).min(end_x);
    let min_y = 0.0_f64.min(bg_y).min(start_y).min(end_y);
    let max_x = A4_PAPER_WIDTH_MM
        .max(bg_x + bg_w)
        .max(start_x + res.frame_width_mm)
        .max(end_x + res.frame_width_mm);
    let max_y = A4_PAPER_HEIGHT_MM
        .max(bg_y + bg_h)
        .max(start_y + res.frame_height_mm)
        .max(end_y + res.frame_height_mm);

    let span_w = (max_x - min_x).max(A4_PAPER_WIDTH_MM);
    let span_h = (max_y - min_y).max(A4_PAPER_HEIGHT_MM);
    let pad = span_w.max(span_h) * 0.14;

    let vb_x = min_x - pad;
    let vb_y = min_y - pad;
    let vb_w = span_w + pad * 2.0;
    let vb_h = span_h + pad * 2.0;
    let view_box = format!("{vb_x:.2} {vb_y:.2} {vb_w:.2} {vb_h:.2}");

    // 線の太さや文字サイズを viewBox に応じてスケーリングし、長尺パンでも潰れないようにする
    let scale_unit = (vb_w / 520.0).max(0.65);
    let stroke_thin = 1.2 * scale_unit;
    let stroke_med = 2.0 * scale_unit;
    let stroke_arrow = 3.2 * scale_unit;
    let font_sm = 10.5 * scale_unit;
    let font_md = 12.5 * scale_unit;
    let dash_a4 = format!("{:.2} {:.2}", 5.0 * scale_unit, 4.0 * scale_unit);
    let dash_end = format!("{:.2} {:.2}", 6.0 * scale_unit, 4.0 * scale_unit);

    // 移動矢印の始点・終点（STARTフレーム中央 → ENDフレーム中央）
    let c1_x = start_x + res.frame_width_mm / 2.0;
    let c1_y = start_y + res.frame_height_mm / 2.0;
    let c2_x = end_x + res.frame_width_mm / 2.0;
    let c2_y = end_y + res.frame_height_mm / 2.0;
    let has_movement = res.travel_total_mm > 0.01;

    // 矢印ラベルの中点
    let mid_x = (c1_x + c2_x) / 2.0;
    let mid_y = (c1_y + c2_y) / 2.0 - 10.0 * scale_unit;

    // タップ穴（作画用紙上部の3つの穴）の座標
    let peg_y = 10.0_f64;
    let peg_center_x = A4_PAPER_WIDTH_MM / 2.0;
    let peg_r = 3.2_f64;

    // ステータス判定
    let status_class = if res.fits_within_a4 {
        "a4-badge a4-badge-ok"
    } else {
        "a4-badge a4-badge-warn"
    };
    let status_label = if res.fits_within_a4 {
        "A4用紙内に収まります"
    } else {
        "A4用紙を超過（ロングBG / 継ぎ足し必要）"
    };

    rsx! {
        section { class: "card a4-card",
            div { class: "card-header-row",
                div {
                    h2 { class: "card-title", "A4作画用紙 移動目安プレビュー" }
                    p { class: "card-subtitle", "スタンダードA4横（297 × 210 mm）基準での移動量と必要BG領域" }
                }
                span { class: "{status_class}", "{status_label}" }
            }

            div { class: "a4-svg-wrap",
                svg {
                    class: "a4-svg",
                    view_box: "{view_box}",
                    xmlns: "http://www.w3.org/2000/svg",
                    defs {
                        marker {
                            id: "pan-arrowhead",
                            marker_width: "10",
                            marker_height: "8",
                            ref_x: "8.5",
                            ref_y: "4",
                            orient: "auto",
                            polygon {
                                points: "0 0, 10 4, 0 8",
                                fill: "#f59e0b",
                            }
                        }
                    }

                    // 1. 必要BG領域（塗り足し込み）
                    rect {
                        x: "{bg_x:.2}",
                        y: "{bg_y:.2}",
                        width: "{bg_w:.2}",
                        height: "{bg_h:.2}",
                        fill: "rgba(168, 85, 247, 0.14)",
                        stroke: "#c084fc",
                        stroke_width: "{stroke_thin:.2}",
                        rx: "{2.0 * scale_unit:.2}",
                    }
                    text {
                        x: "{bg_x + 4.0 * scale_unit:.2}",
                        y: "{bg_y - 5.0 * scale_unit:.2}",
                        fill: "#d8b4fe",
                        font_size: "{font_sm:.2}",
                        font_weight: "600",
                        "必要BG: {res.bg_width_mm:.1} × {res.bg_height_mm:.1} mm ({res.bg_width_px} × {res.bg_height_px} px)"
                    }

                    // 2. スタンダードA4作画用紙 (297 x 210 mm)
                    rect {
                        x: "0",
                        y: "0",
                        width: "{A4_PAPER_WIDTH_MM:.2}",
                        height: "{A4_PAPER_HEIGHT_MM:.2}",
                        fill: "rgba(248, 250, 252, 0.06)",
                        stroke: "#94a3b8",
                        stroke_width: "{stroke_med:.2}",
                        stroke_dasharray: "{dash_a4}",
                    }
                    // タップ穴（アニメ作画用紙の目印）
                    circle {
                        cx: "{peg_center_x:.2}",
                        cy: "{peg_y:.2}",
                        r: "{peg_r:.2}",
                        fill: "none",
                        stroke: "#64748b",
                        stroke_width: "{stroke_thin:.2}",
                    }
                    rect {
                        x: "{peg_center_x - 58.0:.2}",
                        y: "{peg_y - 2.0:.2}",
                        width: "16",
                        height: "4",
                        rx: "2",
                        fill: "none",
                        stroke: "#64748b",
                        stroke_width: "{stroke_thin:.2}",
                    }
                    rect {
                        x: "{peg_center_x + 42.0:.2}",
                        y: "{peg_y - 2.0:.2}",
                        width: "16",
                        height: "4",
                        rx: "2",
                        fill: "none",
                        stroke: "#64748b",
                        stroke_width: "{stroke_thin:.2}",
                    }
                    text {
                        x: "6",
                        y: "{A4_PAPER_HEIGHT_MM + 13.0 * scale_unit:.2}",
                        fill: "#94a3b8",
                        font_size: "{font_sm:.2}",
                        "A4作画用紙 (297 × 210 mm)"
                    }

                    // 3. STARTフレーム
                    rect {
                        x: "{start_x:.2}",
                        y: "{start_y:.2}",
                        width: "{res.frame_width_mm:.2}",
                        height: "{res.frame_height_mm:.2}",
                        fill: "rgba(56, 189, 248, 0.14)",
                        stroke: "#38bdf8",
                        stroke_width: "{stroke_med:.2}",
                    }
                    text {
                        x: "{start_x + 6.0 * scale_unit:.2}",
                        y: "{start_y + 15.0 * scale_unit:.2}",
                        fill: "#7dd3fc",
                        font_size: "{font_sm:.2}",
                        font_weight: "700",
                        "START"
                    }

                    // 4. ENDフレーム（移動がある場合）
                    if has_movement {
                        rect {
                            x: "{end_x:.2}",
                            y: "{end_y:.2}",
                            width: "{res.frame_width_mm:.2}",
                            height: "{res.frame_height_mm:.2}",
                            fill: "rgba(52, 211, 153, 0.12)",
                            stroke: "#34d399",
                            stroke_width: "{stroke_med:.2}",
                            stroke_dasharray: "{dash_end}",
                        }
                        text {
                            x: "{end_x + res.frame_width_mm - 34.0 * scale_unit:.2}",
                            y: "{end_y + res.frame_height_mm - 7.0 * scale_unit:.2}",
                            fill: "#6ee7b7",
                            font_size: "{font_sm:.2}",
                            font_weight: "700",
                            "END"
                        }

                        // 5. 移動矢印（START中央 -> END中央）
                        circle {
                            cx: "{c1_x:.2}",
                            cy: "{c1_y:.2}",
                            r: "{3.6 * scale_unit:.2}",
                            fill: "#38bdf8",
                        }
                        line {
                            x1: "{c1_x:.2}",
                            y1: "{c1_y:.2}",
                            x2: "{c2_x:.2}",
                            y2: "{c2_y:.2}",
                            stroke: "#f59e0b",
                            stroke_width: "{stroke_arrow:.2}",
                            marker_end: "url(#pan-arrowhead)",
                        }
                        text {
                            x: "{mid_x:.2}",
                            y: "{mid_y:.2}",
                            text_anchor: "middle",
                            fill: "#fbbf24",
                            font_size: "{font_md:.2}",
                            font_weight: "700",
                            "移動: {res.travel_total_mm:.1} mm ({res.travel_total_px} px)"
                        }
                    } else {
                        text {
                            x: "{c1_x:.2}",
                            y: "{c1_y:.2}",
                            text_anchor: "middle",
                            fill: "#94a3b8",
                            font_size: "{font_md:.2}",
                            "FIX（移動なし）"
                        }
                    }
                }
            }

            // 凡例 & A4対比メトリクス
            div { class: "a4-metrics",
                div { class: "a4-metric-pill",
                    span { class: "a4-metric-label", "移動量 / A4横幅(297mm)" }
                    strong { class: "a4-metric-value", "{res.travel_to_a4_width_percent:.1}%" }
                }
                div { class: "a4-metric-pill",
                    span { class: "a4-metric-label", "必要BG / A4横比" }
                    strong { class: "a4-metric-value", "{res.bg_to_a4_width_ratio:.2} 枚分" }
                }
                div { class: "a4-metric-pill",
                    span { class: "a4-metric-label", "必要BG / A4縦比" }
                    strong { class: "a4-metric-value", "{res.bg_to_a4_height_ratio:.2} 枚分" }
                }
            }

            div { class: "a4-legend",
                span { class: "legend-item", span { class: "legend-swatch swatch-a4" } "A4作画用紙" }
                span { class: "legend-item", span { class: "legend-swatch swatch-start" } "STARTフレーム" }
                span { class: "legend-item", span { class: "legend-swatch swatch-end" } "ENDフレーム" }
                span { class: "legend-item", span { class: "legend-swatch swatch-arrow" } "移動矢印" }
                span { class: "legend-item", span { class: "legend-swatch swatch-bg" } "必要BG(塗り足し込)" }
            }
        }
    }
}
