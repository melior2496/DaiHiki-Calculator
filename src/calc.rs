//! アニメ制作進行向け「台引き（mm/px・BGサイズ）計算」の純粋計算ロジックモジュール。
//!
//! UI・プラットフォーム依存コードから完全に分離されており、
//! 将来の After Effects スクリプト連携や ShotGrid API 連携のコアライブラリとしても再利用可能。

use std::fmt;

/// 1インチあたりのミリメートル数
pub const MM_PER_INCH: f64 = 25.4;

/// アニメ制作標準フレームレート（24fps: 1秒 = 24コマ）
pub const FPS_ANIME: u32 = 24;

/// スタンダード作画用紙 A4（横向き）の幅 (mm)
pub const A4_PAPER_WIDTH_MM: f64 = 297.0;

/// スタンダード作画用紙 A4（横向き）の高さ (mm)
pub const A4_PAPER_HEIGHT_MM: f64 = 210.0;

/// 浮動小数点誤差による意図しない +1px 切り上げを防ぐための許容誤差
const FLOAT_EPSILON: f64 = 1e-9;

/// 異常な大数値によるオーバーフローやレイアウト破綻を防ぐ上限値
pub const MAX_DPI: f64 = 10_000.0;
pub const MAX_DIMENSION_MM: f64 = 100_000.0;
pub const MAX_SPEED_MM_PER_FRAME: f64 = 10_000.0;
pub const MAX_TOTAL_FRAMES: u32 = 1_000_000;

/// 解像度プリセット (DPI)
pub const DPI_PRESETS: &[f64] = &[72.0, 144.0, 200.0, 300.0];

/// 作画フレームサイズプリセット
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub width_mm: f64,
    pub height_mm: f64,
}

pub const FRAME_PRESETS: &[FramePreset] = &[
    FramePreset {
        id: "100f_16_9",
        label: "標準 100フレ (16:9 / 10inch)",
        width_mm: 254.0,
        height_mm: 142.875,
    },
    FramePreset {
        id: "120f_16_9",
        label: "120フレ (16:9 / 12inch)",
        width_mm: 304.8,
        height_mm: 171.45,
    },
    FramePreset {
        id: "100f_4_3",
        label: "標準 4:3 (10inch)",
        width_mm: 254.0,
        height_mm: 190.5,
    },
    FramePreset {
        id: "100f_scope",
        label: "シネスコ 2.35:1 (10inch幅)",
        width_mm: 254.0,
        height_mm: 108.085,
    },
];

/// 端数処理モード
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    /// 切り上げ（BG発注用デフォルト：サイズ不足を防止）
    Ceil,
    /// 四捨五入
    Round,
}

impl RoundingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ceil => "切り上げ（BG発注推奨）",
            Self::Round => "四捨五入",
        }
    }
}

/// 塗り足し（マージン）の指定単位
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginUnit {
    Mm,
    Px,
}

/// 台引き方向
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanDirection {
    /// 横引き（左右パン）
    Horizontal,
    /// 縦引き（上下チルト）
    Vertical,
    /// 斜め引き（水平基準の角度 0°〜90°）
    Diagonal { angle_deg: f64 },
}

impl PanDirection {
    pub fn label(self) -> String {
        match self {
            Self::Horizontal => "横引き（左右）".to_string(),
            Self::Vertical => "縦引き（上下）".to_string(),
            Self::Diagonal { angle_deg } => format!("斜め引き（{angle_deg:.1}°）"),
        }
    }
}

/// 上下左右の塗り足し（マージン）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
    pub unit: MarginUnit,
}

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: 10.0,
            bottom: 10.0,
            left: 10.0,
            right: 10.0,
            unit: MarginUnit::Mm,
        }
    }
}

/// 台引き計算の入力パラメータ
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalcInput {
    pub dpi: f64,
    pub frame_width_mm: f64,
    pub frame_height_mm: f64,
    pub total_frames: u32,
    pub speed_mm_per_frame: f64,
    pub direction: PanDirection,
    pub margins: Margins,
    pub rounding: RoundingMode,
}

impl Default for CalcInput {
    fn default() -> Self {
        Self {
            dpi: 144.0,
            frame_width_mm: 254.0,
            frame_height_mm: 142.875,
            total_frames: 72, // 3+00
            speed_mm_per_frame: 2.0,
            direction: PanDirection::Horizontal,
            margins: Margins::default(),
            rounding: RoundingMode::Ceil,
        }
    }
}

/// 台引き計算の結果
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalcResult {
    pub frame_width_mm: f64,
    pub frame_height_mm: f64,
    pub frame_width_px: u64,
    pub frame_height_px: u64,

    pub speed_mm_per_frame: f64,
    pub speed_px_per_frame: f64,

    pub travel_total_mm: f64,
    pub travel_total_px: u64,
    pub travel_x_mm: f64,
    pub travel_y_mm: f64,
    pub travel_x_px: u64,
    pub travel_y_px: u64,

    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,

    pub bg_width_mm: f64,
    pub bg_height_mm: f64,
    pub bg_width_px: u64,
    pub bg_height_px: u64,

    /// スタンダードA4作画用紙 (297×210mm) に対するBGサイズ比
    pub bg_to_a4_width_ratio: f64,
    pub bg_to_a4_height_ratio: f64,
    /// A4横幅 (297mm) に対する総移動距離の割合（%）
    pub travel_to_a4_width_percent: f64,
    /// A4用紙 (297×210mm) 内に必要BGサイズが収まるか
    pub fits_within_a4: bool,
}

/// 計算・バリデーションエラー
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    InvalidDpi,
    InvalidFrameSize,
    InvalidFrames,
    InvalidSpeed,
    InvalidMargin,
    InvalidAngle,
    Overflow,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDpi => {
                write!(f, "解像度(DPI)は 0 より大きく {MAX_DPI:.0} 以下で入力してください。")
            }
            Self::InvalidFrameSize => {
                write!(
                    f,
                    "フレームサイズ(幅・高さ)は 0 より大きく {MAX_DIMENSION_MM:.0} mm 以下で入力してください。"
                )
            }
            Self::InvalidFrames => {
                write!(
                    f,
                    "総フレーム数は 0 以上 {MAX_TOTAL_FRAMES} 以下で入力してください。"
                )
            }
            Self::InvalidSpeed => {
                write!(
                    f,
                    "引き速度は 0 以上 {MAX_SPEED_MM_PER_FRAME:.0} mm/k 以下で入力してください。"
                )
            }
            Self::InvalidMargin => {
                write!(
                    f,
                    "塗り足し(上下左右)は 0 以上 {MAX_DIMENSION_MM:.0} 以下で入力してください。"
                )
            }
            Self::InvalidAngle => {
                write!(f, "斜め引きの角度は 0°〜90° の範囲で入力してください。")
            }
            Self::Overflow => {
                write!(f, "計算結果が許容上限を超えました。入力値を確認してください。")
            }
        }
    }
}

impl std::error::Error for CalcError {}

/// mm を px に換算する (`px = mm / 25.4 * dpi`)
pub fn mm_to_px(mm: f64, dpi: f64) -> Result<f64, CalcError> {
    if !dpi.is_finite() || dpi <= 0.0 || dpi > MAX_DPI {
        return Err(CalcError::InvalidDpi);
    }
    if !mm.is_finite() || mm < 0.0 {
        return Err(CalcError::InvalidFrameSize);
    }
    let px = (mm / MM_PER_INCH) * dpi;
    if !px.is_finite() {
        return Err(CalcError::Overflow);
    }
    Ok(px)
}

/// px を mm に換算する (`mm = px * 25.4 / dpi`)
pub fn px_to_mm(px: f64, dpi: f64) -> Result<f64, CalcError> {
    if !dpi.is_finite() || dpi <= 0.0 || dpi > MAX_DPI {
        return Err(CalcError::InvalidDpi);
    }
    if !px.is_finite() || px < 0.0 {
        return Err(CalcError::InvalidFrameSize);
    }
    let mm = (px * MM_PER_INCH) / dpi;
    if !mm.is_finite() {
        return Err(CalcError::Overflow);
    }
    Ok(mm)
}

/// 「秒＋コマ」（24fps基準）を総フレーム数に換算する
pub fn sec_koma_to_total_frames(seconds: u32, koma: u32) -> Result<u32, CalcError> {
    let total = seconds
        .checked_mul(FPS_ANIME)
        .and_then(|s| s.checked_add(koma))
        .ok_or(CalcError::Overflow)?;
    if total > MAX_TOTAL_FRAMES {
        return Err(CalcError::InvalidFrames);
    }
    Ok(total)
}

/// 総フレーム数を「秒＋コマ」（24fps基準）に換算する
pub fn total_frames_to_sec_koma(total_frames: u32) -> (u32, u32) {
    (total_frames / FPS_ANIME, total_frames % FPS_ANIME)
}

/// 端数処理モードを適用して整数ピクセル値に変換する
pub fn apply_rounding(value: f64, mode: RoundingMode) -> Result<u64, CalcError> {
    if !value.is_finite() || value < 0.0 {
        return Err(CalcError::Overflow);
    }
    let rounded = match mode {
        RoundingMode::Ceil => {
            let nearest = value.round();
            if (value - nearest).abs() <= FLOAT_EPSILON {
                nearest
            } else {
                value.ceil()
            }
        }
        RoundingMode::Round => value.round(),
    };
    if !rounded.is_finite() || rounded < 0.0 || rounded > (u64::MAX as f64) {
        return Err(CalcError::Overflow);
    }
    Ok(rounded as u64)
}

/// 入力値を検証し、台引き（総移動距離・必要BGサイズ・A4比）を計算する
pub fn calculate(input: &CalcInput) -> Result<CalcResult, CalcError> {
    if !input.dpi.is_finite() || input.dpi <= 0.0 || input.dpi > MAX_DPI {
        return Err(CalcError::InvalidDpi);
    }
    if !input.frame_width_mm.is_finite()
        || !input.frame_height_mm.is_finite()
        || input.frame_width_mm <= 0.0
        || input.frame_height_mm <= 0.0
        || input.frame_width_mm > MAX_DIMENSION_MM
        || input.frame_height_mm > MAX_DIMENSION_MM
    {
        return Err(CalcError::InvalidFrameSize);
    }
    if input.total_frames > MAX_TOTAL_FRAMES {
        return Err(CalcError::InvalidFrames);
    }
    if !input.speed_mm_per_frame.is_finite()
        || input.speed_mm_per_frame < 0.0
        || input.speed_mm_per_frame > MAX_SPEED_MM_PER_FRAME
    {
        return Err(CalcError::InvalidSpeed);
    }

    let raw_margins = [
        input.margins.top,
        input.margins.bottom,
        input.margins.left,
        input.margins.right,
    ];
    for m in raw_margins {
        if !m.is_finite() || m < 0.0 || m > MAX_DIMENSION_MM {
            return Err(CalcError::InvalidMargin);
        }
    }

    let (margin_top_mm, margin_bottom_mm, margin_left_mm, margin_right_mm) =
        match input.margins.unit {
            MarginUnit::Mm => (
                input.margins.top,
                input.margins.bottom,
                input.margins.left,
                input.margins.right,
            ),
            MarginUnit::Px => (
                px_to_mm(input.margins.top, input.dpi)?,
                px_to_mm(input.margins.bottom, input.dpi)?,
                px_to_mm(input.margins.left, input.dpi)?,
                px_to_mm(input.margins.right, input.dpi)?,
            ),
        };

    let travel_total_mm = input.speed_mm_per_frame * f64::from(input.total_frames);
    if !travel_total_mm.is_finite() {
        return Err(CalcError::Overflow);
    }

    let (travel_x_mm, travel_y_mm) = match input.direction {
        PanDirection::Horizontal => (travel_total_mm, 0.0),
        PanDirection::Vertical => (0.0, travel_total_mm),
        PanDirection::Diagonal { angle_deg } => {
            if !angle_deg.is_finite() || !(0.0..=90.0).contains(&angle_deg) {
                return Err(CalcError::InvalidAngle);
            }
            let rad = angle_deg.to_radians();
            (travel_total_mm * rad.cos(), travel_total_mm * rad.sin())
        }
    };

    let bg_width_mm = input.frame_width_mm + travel_x_mm + margin_left_mm + margin_right_mm;
    let bg_height_mm = input.frame_height_mm + travel_y_mm + margin_top_mm + margin_bottom_mm;
    if !bg_width_mm.is_finite() || !bg_height_mm.is_finite() {
        return Err(CalcError::Overflow);
    }

    let frame_width_px = apply_rounding(mm_to_px(input.frame_width_mm, input.dpi)?, input.rounding)?;
    let frame_height_px =
        apply_rounding(mm_to_px(input.frame_height_mm, input.dpi)?, input.rounding)?;
    let speed_px_per_frame = mm_to_px(input.speed_mm_per_frame, input.dpi)?;

    let travel_total_px = apply_rounding(mm_to_px(travel_total_mm, input.dpi)?, input.rounding)?;
    let travel_x_px = apply_rounding(mm_to_px(travel_x_mm, input.dpi)?, input.rounding)?;
    let travel_y_px = apply_rounding(mm_to_px(travel_y_mm, input.dpi)?, input.rounding)?;

    let bg_width_px = apply_rounding(mm_to_px(bg_width_mm, input.dpi)?, input.rounding)?;
    let bg_height_px = apply_rounding(mm_to_px(bg_height_mm, input.dpi)?, input.rounding)?;

    let bg_to_a4_width_ratio = bg_width_mm / A4_PAPER_WIDTH_MM;
    let bg_to_a4_height_ratio = bg_height_mm / A4_PAPER_HEIGHT_MM;
    let travel_to_a4_width_percent = (travel_total_mm / A4_PAPER_WIDTH_MM) * 100.0;
    let fits_within_a4 =
        bg_width_mm <= A4_PAPER_WIDTH_MM + FLOAT_EPSILON && bg_height_mm <= A4_PAPER_HEIGHT_MM + FLOAT_EPSILON;

    Ok(CalcResult {
        frame_width_mm: input.frame_width_mm,
        frame_height_mm: input.frame_height_mm,
        frame_width_px,
        frame_height_px,
        speed_mm_per_frame: input.speed_mm_per_frame,
        speed_px_per_frame,
        travel_total_mm,
        travel_total_px,
        travel_x_mm,
        travel_y_mm,
        travel_x_px,
        travel_y_px,
        margin_top_mm,
        margin_bottom_mm,
        margin_left_mm,
        margin_right_mm,
        bg_width_mm,
        bg_height_mm,
        bg_width_px,
        bg_height_px,
        bg_to_a4_width_ratio,
        bg_to_a4_height_ratio,
        travel_to_a4_width_percent,
        fits_within_a4,
    })
}

/// ShotGrid やチャット（Slack / Teams）にそのまま貼れる「発注用テキスト」を生成する
pub fn format_order_text(input: &CalcInput, res: &CalcResult) -> String {
    let (sec, koma) = total_frames_to_sec_koma(input.total_frames);
    let mut out = String::new();
    out.push_str("【BG発注仕様（台引き計算）】\n");
    out.push_str(&format!(
        "■ 解像度: {:.0} dpi（端数処理: {}）\n",
        input.dpi,
        input.rounding.label()
    ));
    out.push_str(&format!(
        "■ 作画フレーム: {:.2} × {:.2} mm（{} × {} px）\n",
        res.frame_width_mm, res.frame_height_mm, res.frame_width_px, res.frame_height_px
    ));
    out.push_str(&format!(
        "■ 尺: {}+{:02}（{}k / 24fps）\n",
        sec, koma, input.total_frames
    ));
    out.push_str(&format!(
        "■ 引き速度: {:.2} mm/k（{:.2} px/k） / 方向: {}\n",
        res.speed_mm_per_frame,
        res.speed_px_per_frame,
        input.direction.label()
    ));
    out.push_str(&format!(
        "■ 総移動距離: {:.2} mm（{} px）",
        res.travel_total_mm, res.travel_total_px
    ));
    if matches!(input.direction, PanDirection::Diagonal { .. }) {
        out.push_str(&format!(
            " [X: {:.2} mm ({} px) / Y: {:.2} mm ({} px)]",
            res.travel_x_mm, res.travel_x_px, res.travel_y_mm, res.travel_y_px
        ));
    }
    out.push('\n');
    out.push_str(&format!(
        "■ 塗り足し: 上{:.1} / 下{:.1} / 左{:.1} / 右{:.1} mm\n",
        res.margin_top_mm, res.margin_bottom_mm, res.margin_left_mm, res.margin_right_mm
    ));
    out.push_str(&format!(
        "■ 必要BGサイズ: {:.2} × {:.2} mm（{} × {} px）\n",
        res.bg_width_mm, res.bg_height_mm, res.bg_width_px, res.bg_height_px
    ));
    out.push_str(&format!(
        "■ A4作画用紙目安: 横 {:.2}枚分 × 縦 {:.2}枚分（A4: 297×210mm基準 / {}）",
        res.bg_to_a4_width_ratio,
        res.bg_to_a4_height_ratio,
        if res.fits_within_a4 {
            "A4用紙内"
        } else {
            "A4超過・ロングBG"
        }
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn test_01_mm_to_px_144dpi_standard_100f() {
        // 100フレ標準 254mm × 142.875mm @ 144dpi => 1440 × 810 px
        let w = mm_to_px(254.0, 144.0).unwrap();
        let h = mm_to_px(142.875, 144.0).unwrap();
        assert!(approx_eq(w, 1440.0, 1e-9));
        assert!(approx_eq(h, 810.0, 1e-9));
    }

    #[test]
    fn test_02_mm_to_px_72dpi_and_inverse() {
        // 254mm @ 72dpi => 720px, 720px @ 72dpi => 254mm
        let px = mm_to_px(254.0, 72.0).unwrap();
        assert!(approx_eq(px, 720.0, 1e-9));
        let mm = px_to_mm(px, 72.0).unwrap();
        assert!(approx_eq(mm, 254.0, 1e-9));
    }

    #[test]
    fn test_03_sec_koma_to_total_frames_3_12() {
        // 3秒12コマ = 3 * 24 + 12 = 84k
        assert_eq!(sec_koma_to_total_frames(3, 12).unwrap(), 84);
        assert_eq!(sec_koma_to_total_frames(0, 0).unwrap(), 0);
        assert_eq!(sec_koma_to_total_frames(1, 24).unwrap(), 48);
    }

    #[test]
    fn test_04_total_frames_to_sec_koma_roundtrip() {
        assert_eq!(total_frames_to_sec_koma(84), (3, 12));
        assert_eq!(total_frames_to_sec_koma(0), (0, 0));
        assert_eq!(total_frames_to_sec_koma(24), (1, 0));
        assert_eq!(total_frames_to_sec_koma(143), (5, 23));
    }

    #[test]
    fn test_05_rounding_ceil_vs_round_boundaries() {
        // ちょうど整数（浮動小数点誤差含む）は切り上げでも +1 されない
        assert_eq!(apply_rounding(1440.0, RoundingMode::Ceil).unwrap(), 1440);
        assert_eq!(
            apply_rounding(1440.0000000000002, RoundingMode::Ceil).unwrap(),
            1440
        );
        // わずかな端数（0.01px等）は切り上げで +1、四捨五入で切り捨て
        assert_eq!(apply_rounding(1440.01, RoundingMode::Ceil).unwrap(), 1441);
        assert_eq!(apply_rounding(1440.01, RoundingMode::Round).unwrap(), 1440);
        // 0.5 境界
        assert_eq!(apply_rounding(100.49, RoundingMode::Round).unwrap(), 100);
        assert_eq!(apply_rounding(100.5, RoundingMode::Round).unwrap(), 101);
        assert_eq!(apply_rounding(100.5, RoundingMode::Ceil).unwrap(), 101);
    }

    #[test]
    fn test_06_horizontal_pan_bg_size_calculation() {
        // 144dpi, 100フレ(254x142.875mm), 3+12(84k), 2mm/k, 横引き, 塗り足し上下左右10mm, 切り上げ
        let input = CalcInput {
            dpi: 144.0,
            frame_width_mm: 254.0,
            frame_height_mm: 142.875,
            total_frames: 84,
            speed_mm_per_frame: 2.0,
            direction: PanDirection::Horizontal,
            margins: Margins {
                top: 10.0,
                bottom: 10.0,
                left: 10.0,
                right: 10.0,
                unit: MarginUnit::Mm,
            },
            rounding: RoundingMode::Ceil,
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.frame_width_px, 1440);
        assert_eq!(res.frame_height_px, 810);
        assert!(approx_eq(res.travel_total_mm, 168.0, 1e-9));
        // 168 / 25.4 * 144 = 952.4409... -> ceil = 953
        assert_eq!(res.travel_total_px, 953);
        // BG width = 254 + 168 + 20 = 442mm -> 442 / 25.4 * 144 = 2505.8267... -> ceil = 2506
        assert!(approx_eq(res.bg_width_mm, 442.0, 1e-9));
        assert_eq!(res.bg_width_px, 2506);
        // BG height = 142.875 + 20 = 162.875mm -> 162.875 / 25.4 * 144 = 923.3858... -> ceil = 924
        assert!(approx_eq(res.bg_height_mm, 162.875, 1e-9));
        assert_eq!(res.bg_height_px, 924);
        assert!(!res.fits_within_a4);
    }

    #[test]
    fn test_07_vertical_pan_and_px_margins() {
        let input = CalcInput {
            dpi: 144.0,
            frame_width_mm: 254.0,
            frame_height_mm: 142.875,
            total_frames: 24,
            speed_mm_per_frame: 1.0,
            direction: PanDirection::Vertical,
            margins: Margins {
                top: 50.0,
                bottom: 50.0,
                left: 30.0,
                right: 30.0,
                unit: MarginUnit::Px,
            },
            rounding: RoundingMode::Round,
        };
        let res = calculate(&input).unwrap();
        // 横幅はフレーム1440px + 左30px + 右30px = 1500px
        assert_eq!(res.bg_width_px, 1500);
        assert!(approx_eq(res.travel_x_mm, 0.0, 1e-9));
        assert!(approx_eq(res.travel_y_mm, 24.0, 1e-9));
    }

    #[test]
    fn test_08_diagonal_pan_45_deg() {
        let input = CalcInput {
            dpi: 144.0,
            frame_width_mm: 254.0,
            frame_height_mm: 142.875,
            total_frames: 100,
            speed_mm_per_frame: 1.0,
            direction: PanDirection::Diagonal { angle_deg: 45.0 },
            margins: Margins {
                top: 0.0,
                bottom: 0.0,
                left: 0.0,
                right: 0.0,
                unit: MarginUnit::Mm,
            },
            rounding: RoundingMode::Ceil,
        };
        let res = calculate(&input).unwrap();
        let expected_axis = 100.0 * std::f64::consts::FRAC_1_SQRT_2;
        assert!(approx_eq(res.travel_x_mm, expected_axis, 1e-9));
        assert!(approx_eq(res.travel_y_mm, expected_axis, 1e-9));
    }

    #[test]
    fn test_09_zero_frames_and_zero_speed_safe() {
        // 0コマ / 速度0（フィックスカット）でもクラッシュせずフレーム＋塗り足しのみ返す
        let input = CalcInput {
            total_frames: 0,
            speed_mm_per_frame: 0.0,
            margins: Margins {
                top: 0.0,
                bottom: 0.0,
                left: 0.0,
                right: 0.0,
                unit: MarginUnit::Mm,
            },
            ..CalcInput::default()
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.travel_total_px, 0);
        assert_eq!(res.bg_width_px, 1440);
        assert_eq!(res.bg_height_px, 810);
        assert!(res.fits_within_a4);
    }

    #[test]
    fn test_10_negative_and_zero_invalid_inputs_rejected() {
        // DPI <= 0
        assert_eq!(
            calculate(&CalcInput {
                dpi: 0.0,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidDpi)
        );
        assert_eq!(
            calculate(&CalcInput {
                dpi: -144.0,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidDpi)
        );
        // フレームサイズ <= 0
        assert_eq!(
            calculate(&CalcInput {
                frame_width_mm: 0.0,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidFrameSize)
        );
        // 負の引き速度
        assert_eq!(
            calculate(&CalcInput {
                speed_mm_per_frame: -1.5,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidSpeed)
        );
        // 負の塗り足し
        assert_eq!(
            calculate(&CalcInput {
                margins: Margins {
                    left: -5.0,
                    ..Margins::default()
                },
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidMargin)
        );
        // 不正角度
        assert_eq!(
            calculate(&CalcInput {
                direction: PanDirection::Diagonal { angle_deg: 120.0 },
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidAngle)
        );
    }

    #[test]
    fn test_11_extreme_large_and_nan_inf_inputs_safe() {
        assert_eq!(
            calculate(&CalcInput {
                dpi: f64::NAN,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidDpi)
        );
        assert_eq!(
            calculate(&CalcInput {
                dpi: f64::INFINITY,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidDpi)
        );
        assert_eq!(
            calculate(&CalcInput {
                frame_width_mm: 1e12,
                ..CalcInput::default()
            }),
            Err(CalcError::InvalidFrameSize)
        );
        assert_eq!(
            sec_koma_to_total_frames(u32::MAX, 10),
            Err(CalcError::Overflow)
        );
        assert_eq!(
            sec_koma_to_total_frames(100_000, 0),
            Err(CalcError::InvalidFrames)
        );
    }

    #[test]
    fn test_12_order_text_format_contains_key_specs() {
        let input = CalcInput {
            total_frames: 84,
            ..CalcInput::default()
        };
        let res = calculate(&input).unwrap();
        let text = format_order_text(&input, &res);
        assert!(text.contains("144 dpi"));
        assert!(text.contains("3+12（84k"));
        assert!(text.contains("2506 × 924 px"));
        assert!(text.contains("A4作画用紙目安"));
    }
}
