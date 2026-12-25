//! Pure usage-math helpers shared by the refresh loop and the renderer.
//! Ported from the Electron-era `lib/widget-core.js` so the same invariants
//! are testable on the Rust side.
#![allow(dead_code)]

pub fn normalize_display_mode(mode: &str) -> String {
    match mode.to_ascii_lowercase().as_str() {
        "left" => "left".into(),
        _ => "used".into(),
    }
}

pub fn mode_label(mode: &str) -> String {
    normalize_display_mode(mode).to_ascii_uppercase()
}

pub fn clamp_percent(value: Option<f64>) -> u32 {
    let Some(v) = value else { return 0 };
    if !v.is_finite() {
        return 0;
    }
    v.round().clamp(0.0, 100.0) as u32
}

pub fn compute_display_percent(used_percent: Option<f64>, mode: &str) -> u32 {
    let used = clamp_percent(used_percent);
    if normalize_display_mode(mode) == "left" {
        100 - used
    } else {
        used
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_display_mode_falls_back_to_used() {
        assert_eq!(normalize_display_mode("left"), "left");
        assert_eq!(normalize_display_mode("LEFT"), "left");
        assert_eq!(normalize_display_mode("used"), "used");
        assert_eq!(normalize_display_mode(""), "used");
        assert_eq!(normalize_display_mode("garbage"), "used");
    }

    #[test]
    fn mode_label_uppercases() {
        assert_eq!(mode_label("left"), "LEFT");
        assert_eq!(mode_label("used"), "USED");
        assert_eq!(mode_label("garbage"), "USED");
    }

    #[test]
    fn clamp_percent_handles_edges() {
        assert_eq!(clamp_percent(None), 0);
        assert_eq!(clamp_percent(Some(f64::NAN)), 0);
        assert_eq!(clamp_percent(Some(-5.0)), 0);
        assert_eq!(clamp_percent(Some(0.0)), 0);
        assert_eq!(clamp_percent(Some(33.4)), 33);
        assert_eq!(clamp_percent(Some(33.6)), 34);
        assert_eq!(clamp_percent(Some(101.0)), 100);
    }

    #[test]
    fn compute_display_percent_inverts_for_left() {
        assert_eq!(compute_display_percent(Some(20.0), "used"), 20);
        assert_eq!(compute_display_percent(Some(20.0), "left"), 80);
        assert_eq!(compute_display_percent(None, "left"), 100);
        assert_eq!(compute_display_percent(Some(120.0), "used"), 100);
    }
}
