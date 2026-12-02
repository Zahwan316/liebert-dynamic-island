use chrono::{DateTime, FixedOffset, Local, NaiveDateTime, TimeZone};

fn known_zone(tz_name: &str) -> Option<(i32, &'static str)> {
    match tz_name.trim() {
        "UTC" | "Etc/UTC" | "GMT" | "Etc/GMT" => Some((0, "UTC")),
        "Asia/Jakarta" => Some((7 * 3600, "WIB")),
        "Asia/Makassar" => Some((8 * 3600, "WITA")),
        "Asia/Jayapura" => Some((9 * 3600, "WIT")),
        "Asia/Singapore" => Some((8 * 3600, "SGT")),
        "Asia/Kuala_Lumpur" => Some((8 * 3600, "MYT")),
        "Asia/Bangkok" => Some((7 * 3600, "ICT")),
        "Asia/Ho_Chi_Minh" | "Asia/Saigon" => Some((7 * 3600, "ICT")),
        "Asia/Manila" => Some((8 * 3600, "PHT")),
        "Asia/Tokyo" => Some((9 * 3600, "JST")),
        "Asia/Seoul" => Some((9 * 3600, "KST")),
        "Asia/Shanghai" | "Asia/Hong_Kong" | "Asia/Taipei" => Some((8 * 3600, "CST")),
        "Asia/Kolkata" | "Asia/Calcutta" => Some((5 * 3600 + 1800, "IST")),
        "Asia/Dubai" => Some((4 * 3600, "GST")),
        "Asia/Riyadh" => Some((3 * 3600, "AST")),
        "Australia/Sydney" => Some((10 * 3600, "AEST")),
        "Australia/Perth" => Some((8 * 3600, "AWST")),
        "Pacific/Auckland" => Some((12 * 3600, "NZST")),
        "Europe/London" => Some((0, "GMT")),
        "Europe/Berlin" | "Europe/Paris" | "Europe/Amsterdam" | "Europe/Rome" | "Europe/Madrid" => {
            Some((3600, "CET"))
        }
        "Europe/Moscow" => Some((3 * 3600, "MSK")),
        "America/New_York" | "US/Eastern" => Some((-5 * 3600, "EST")),
        "America/Chicago" | "US/Central" => Some((-6 * 3600, "CST")),
        "America/Denver" | "US/Mountain" => Some((-7 * 3600, "MST")),
        "America/Los_Angeles" | "US/Pacific" => Some((-8 * 3600, "PST")),
        "America/Sao_Paulo" => Some((-3 * 3600, "BRT")),
        _ => None,
    }
}

fn parse_fixed_offset_str(tz_name: &str) -> Option<(i32, &'static str)> {
    let trimmed = tz_name.trim();
    let rest = trimmed
        .strip_prefix("UTC")
        .or_else(|| trimmed.strip_prefix("GMT"))
        .unwrap_or(trimmed);
    let sign = if rest.starts_with('+') {
        1
    } else if rest.starts_with('-') {
        -1
    } else {
        return None;
    };
    let digits = &rest[1..];
    let (h, m) = if let Some((hs, ms)) = digits.split_once(':') {
        (hs.parse::<i32>().ok()?, ms.parse::<i32>().ok()?)
    } else if digits.len() == 4 {
        (
            digits[..2].parse::<i32>().ok()?,
            digits[2..].parse::<i32>().ok()?,
        )
    } else if !digits.is_empty() && digits.len() <= 2 {
        (digits.parse::<i32>().ok()?, 0)
    } else {
        return None;
    };
    if h > 23 || m > 59 {
        return None;
    }
    Some((sign * (h * 3600 + m * 60), "UTC"))
}

#[cfg(unix)]
fn resolve_unix_tzif(tz_name: &str, utc_ts: i64) -> Option<(i32, String)> {
    let clean = tz_name.trim().trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return None;
    }
    let path = std::path::Path::new("/usr/share/zoneinfo").join(clean);
    let bytes = std::fs::read(path).ok()?;
    parse_tzif(&bytes, utc_ts)
}

#[cfg(any(unix, test))]
fn parse_tzif(bytes: &[u8], utc_ts: i64) -> Option<(i32, String)> {
    if bytes.len() < 44 || &bytes[..4] != b"TZif" {
        return None;
    }
    let version = bytes[4];
    let be_u32 = |off: usize| -> Option<usize> {
        let s = bytes.get(off..off + 4)?;
        Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize)
    };
    let v1_isutcnt = be_u32(20)?;
    let v1_isstdcnt = be_u32(24)?;
    let v1_leapcnt = be_u32(28)?;
    let v1_timecnt = be_u32(32)?;
    let v1_typecnt = be_u32(36)?;
    let v1_charcnt = be_u32(40)?;

    let v1_data_len = v1_timecnt
        .checked_mul(5)?
        .checked_add(v1_typecnt.checked_mul(6)?)?
        .checked_add(v1_charcnt)?
        .checked_add(v1_leapcnt.checked_mul(8)?)?
        .checked_add(v1_isstdcnt)?
        .checked_add(v1_isutcnt)?;

    let (hdr_off, is_64) = if version == b'2' || version == b'3' {
        let v2_hdr = 44usize.checked_add(v1_data_len)?;
        if bytes.get(v2_hdr..v2_hdr + 4) == Some(b"TZif") {
            (v2_hdr, true)
        } else {
            (0, false)
        }
    } else {
        (0, false)
    };

    let tzh_be = |rel: usize| -> Option<usize> {
        let off = hdr_off + rel;
        let s = bytes.get(off..off + 4)?;
        Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize)
    };
    let timecnt = tzh_be(32)?;
    let typecnt = tzh_be(36)?;
    let charcnt = tzh_be(40)?;
    if typecnt == 0 {
        return None;
    }

    let time_sz = if is_64 { 8 } else { 4 };
    let times_off = hdr_off + 44;
    let types_off = times_off.checked_add(timecnt.checked_mul(time_sz)?)?;
    let ttinfos_off = types_off.checked_add(timecnt)?;
    let chars_off = ttinfos_off.checked_add(typecnt.checked_mul(6)?)?;
    let chars = bytes.get(chars_off..chars_off.checked_add(charcnt)?)?;

    let mut chosen_type = 0usize;
    for i in 0..timecnt {
        let pos = times_off + i * time_sz;
        let t = if is_64 {
            let s = bytes.get(pos..pos + 8)?;
            i64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
        } else {
            let s = bytes.get(pos..pos + 4)?;
            i64::from(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
        };
        if utc_ts >= t {
            chosen_type = *bytes.get(types_off + i)? as usize;
        } else {
            break;
        }
    }
    if chosen_type >= typecnt {
        chosen_type = 0;
    }
    let tt_off = ttinfos_off + chosen_type * 6;
    let tt = bytes.get(tt_off..tt_off + 6)?;
    let utoff = i32::from_be_bytes([tt[0], tt[1], tt[2], tt[3]]);
    let abbr_idx = tt[5] as usize;
    let abbr = chars
        .get(abbr_idx..)
        .map(|tail| {
            let nul = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
            String::from_utf8_lossy(&tail[..nul]).into_owned()
        })
        .unwrap_or_default();
    Some((utoff, abbr))
}

pub fn resolve_timezone_at(tz_name: &str, utc_ts: i64) -> Option<(FixedOffset, String)> {
    let trimmed = tz_name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("local") {
        return None;
    }

    #[cfg(unix)]
    if let Some((secs, abbr)) = resolve_unix_tzif(trimmed, utc_ts)
        && let Some(off) = FixedOffset::east_opt(secs)
    {
        return Some((off, abbr));
    }

    if let Some((secs, abbr)) = known_zone(trimmed).or_else(|| parse_fixed_offset_str(trimmed))
        && let Some(off) = FixedOffset::east_opt(secs)
    {
        return Some((off, abbr.to_owned()));
    }
    let _ = utc_ts;
    None
}

pub fn is_valid_timezone(tz_name: &str) -> bool {
    let trimmed = tz_name.trim();
    if trimmed.eq_ignore_ascii_case("local") || trimmed.eq_ignore_ascii_case("utc") {
        return true;
    }
    if known_zone(trimmed).is_some() || parse_fixed_offset_str(trimmed).is_some() {
        return true;
    }
    #[cfg(unix)]
    {
        let clean = trimmed.trim_start_matches('/');
        if !clean.is_empty()
            && !clean.contains("..")
            && std::path::Path::new("/usr/share/zoneinfo")
                .join(clean)
                .is_file()
        {
            return true;
        }
    }
    false
}

pub fn naive_local_to_utc_ts(ndt: NaiveDateTime, tz_name: &str) -> Option<i64> {
    let approx = ndt.and_utc().timestamp();
    if let Some((off, _)) = resolve_timezone_at(tz_name, approx) {
        return Some(approx - i64::from(off.local_minus_utc()));
    }
    Local
        .from_local_datetime(&ndt)
        .earliest()
        .map(|dt| dt.timestamp())
}

pub fn utc_to_tz_naive(utc_ts: i64, tz_name: &str) -> NaiveDateTime {
    if let Some((off, _)) = resolve_timezone_at(tz_name, utc_ts)
        && let Some(dt) = DateTime::from_timestamp(utc_ts, 0)
    {
        return dt.with_timezone(&off).naive_local();
    }
    DateTime::from_timestamp(utc_ts, 0)
        .map(|dt| dt.with_timezone(&Local).naive_local())
        .unwrap_or_else(|| Local::now().naive_local())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn resolves_preset_and_fixed_offsets() {
        let utc_dt = Utc.with_ymd_and_hms(2026, 11, 25, 15, 5, 9).unwrap();
        let (off, abbr) = resolve_timezone_at("Asia/Jakarta", utc_dt.timestamp()).unwrap();
        assert_eq!(off.local_minus_utc(), 7 * 3600);
        assert_eq!(abbr, "WIB");

        let (off2, _) = resolve_timezone_at("UTC+05:30", utc_dt.timestamp()).unwrap();
        assert_eq!(off2.local_minus_utc(), 5 * 3600 + 1800);
    }

    #[test]
    fn parses_minimal_tzif2_block() {
        // Minimal valid TZif2 header with 0 transitions, 1 type (+07:00), "WIB\0".
        let mut buf = vec![0u8; 44 + 6 + 4 + 44 + 6 + 4];
        buf[0..5].copy_from_slice(b"TZif2");
        buf[39] = 1; // v1 typecnt = 1
        buf[43] = 4; // v1 charcnt = 4
        buf[44..48].copy_from_slice(&25200i32.to_be_bytes());
        buf[50..54].copy_from_slice(b"WIB\0");

        let v2 = 44 + 10;
        buf[v2..v2 + 5].copy_from_slice(b"TZif2");
        buf[v2 + 39] = 1;
        buf[v2 + 43] = 4;
        buf[v2 + 44..v2 + 48].copy_from_slice(&25200i32.to_be_bytes());
        buf[v2 + 50..v2 + 54].copy_from_slice(b"WIB\0");

        let (off, abbr) = parse_tzif(&buf, 1_700_000_000).expect("valid tzif2");
        assert_eq!(off, 25200);
        assert_eq!(abbr, "WIB");
    }
}
