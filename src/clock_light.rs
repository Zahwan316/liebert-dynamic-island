use chrono::{DateTime, Local, Timelike, Utc};

#[allow(dead_code)] // Shared lightweight timezone validator without chrono-tz bloat.
pub fn is_valid_timezone(tz_name: &str) -> bool {
    crate::tz::is_valid_timezone(tz_name)
}

#[allow(dead_code)]
pub fn format_clock(
    now_utc: DateTime<Utc>,
    tz_name: &str,
    use_24h: bool,
    show_seconds: bool,
) -> (String, String) {
    let trimmed = tz_name.trim();
    if !trimmed.eq_ignore_ascii_case("local")
        && let Some((off, label)) = crate::tz::resolve_timezone_at(trimmed, now_utc.timestamp())
    {
        let dt = now_utc.with_timezone(&off);
        return (
            format_hms(dt.hour(), dt.minute(), dt.second(), use_24h, show_seconds),
            if label.is_empty() {
                "UTC".to_owned()
            } else {
                label
            },
        );
    }

    let dt = now_utc.with_timezone(&Local);
    let label = if trimmed.eq_ignore_ascii_case("local") || trimmed.is_empty() {
        "Local".to_owned()
    } else {
        trimmed.rsplit('/').next().unwrap_or("Local").to_owned()
    };
    (
        format_hms(dt.hour(), dt.minute(), dt.second(), use_24h, show_seconds),
        label,
    )
}

fn format_hms(hour: u32, min: u32, sec: u32, use_24h: bool, show_seconds: bool) -> String {
    if use_24h {
        if show_seconds {
            format!("{hour:02}:{min:02}:{sec:02}")
        } else {
            format!("{hour:02}:{min:02}")
        }
    } else {
        let (pm, h12) = match hour {
            0 => (false, 12),
            1..=11 => (false, hour),
            12 => (true, 12),
            _ => (true, hour - 12),
        };
        let suffix = if pm { "PM" } else { "AM" };
        if show_seconds {
            format!("{h12:02}:{min:02}:{sec:02} {suffix}")
        } else {
            format!("{h12:02}:{min:02} {suffix}")
        }
    }
}
