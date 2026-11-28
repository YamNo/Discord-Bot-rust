use rand::RngExt;

/// Formats integer numbers with comma separators (e.g. `12500` -> `"12,500"`).
pub fn format_coins(amount: i64) -> String {
    let negative = amount < 0;
    let abs = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(abs.len() + abs.len() / 3 + 2);
    for (i, ch) in abs.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if negative {
        format!("-{formatted}")
    } else {
        formatted
    }
}

/// Formats seconds into clear human-readable duration (e.g. `"7 menit"`, `"12 detik"`).
pub fn format_duration(secs: i64) -> String {
    let secs = secs.max(0);
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let rem = secs % 60;
    if days > 0 {
        format!("{days} hari {hours} jam {mins} menit")
    } else if hours > 0 {
        format!("{hours} jam {mins} menit")
    } else if mins > 0 {
        if rem == 0 {
            format!("{mins} menit")
        } else {
            format!("{mins} menit {rem} detik")
        }
    } else {
        format!("{rem} detik")
    }
}

/// Renders a sleek modern XP progress bar with percentage.
pub fn xp_progress_bar(current_xp: i64, required_xp: i64, width: usize) -> String {
    let req = required_xp.max(1);
    let ratio = (current_xp as f64 / req as f64).clamp(0.0, 1.0);
    let filled = (ratio * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    let pct = (ratio * 100.0).round() as i64;
    let bar_filled = "🟦".repeat(filled);
    let bar_empty = "⬛".repeat(empty);
    format!("{bar_filled}{bar_empty} **{pct}%**")
}

/// Generates a crisp ASCII/block bar for stats and achievements.
pub fn mini_progress_bar(current: i64, target: i64, width: usize) -> String {
    let t = target.max(1);
    let ratio = (current as f64 / t as f64).clamp(0.0, 1.0);
    let filled = (ratio * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    format!(
        "`{}{}` {}/{}",
        "█".repeat(filled),
        "░".repeat(empty),
        current.min(target),
        target
    )
}

/// Generates a 6-character uppercase room code (e.g. `NX4K9A`).
pub fn generate_room_code() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    let mut code = String::with_capacity(6);
    for _ in 0..6 {
        let idx = rng.random_range(0..CHARSET.len());
        code.push(CHARSET[idx] as char);
    }
    code
}

/// Returns current Unix timestamp in seconds.
pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}
