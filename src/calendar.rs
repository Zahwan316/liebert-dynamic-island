use std::collections::HashSet;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use chrono::{
    DateTime, Datelike, Days, Local, Months, NaiveDate, NaiveDateTime, TimeZone, Weekday,
};
use ureq::Agent;

use crate::platform::PlatformEvent;

pub use crate::calendar_types::{
    CalendarCommand, CalendarEvent, UPCOMING_HORIZON_SECS, format_countdown, format_local_time,
    upcoming_events,
};

struct RawVEvent {
    uid: Option<String>,
    summary: String,
    location: Option<String>,
    start_utc: i64,
    end_utc: i64,
    tzid: Option<String>,
    rrule: Option<String>,
    exdates: Vec<i64>,
    recurrence_id: Option<i64>,
}

#[cfg(test)]
pub fn parse_ics(ics: &str) -> Vec<CalendarEvent> {
    let now_utc = chrono::Utc::now().timestamp();
    parse_ics_in_range(ics, now_utc - 86_400, now_utc + 90 * 86_400)
}

pub fn parse_ics_in_range(ics: &str, min_ts: i64, max_ts: i64) -> Vec<CalendarEvent> {
    let unfolded = unfold_ics_lines(ics);
    let mut raw_events = Vec::new();
    let mut in_event = false;
    let mut uid: Option<String> = None;
    let mut summary = String::new();
    let mut location: Option<String> = None;
    let mut start_utc: Option<i64> = None;
    let mut end_utc: Option<i64> = None;
    let mut tzid: Option<String> = None;
    let mut rrule: Option<String> = None;
    let mut exdates: Vec<i64> = Vec::new();
    let mut recurrence_id: Option<i64> = None;

    for line in unfolded {
        match line.as_str() {
            "BEGIN:VEVENT" => {
                in_event = true;
                uid = None;
                summary.clear();
                location = None;
                start_utc = None;
                end_utc = None;
                tzid = None;
                rrule = None;
                exdates.clear();
                recurrence_id = None;
            }
            "END:VEVENT" => {
                if in_event && let Some(start) = start_utc {
                    let end = end_utc.unwrap_or(start);
                    let title = if summary.trim().is_empty() {
                        "(No title)".to_owned()
                    } else {
                        summary.trim().to_owned()
                    };
                    raw_events.push(RawVEvent {
                        uid: uid.take(),
                        summary: title,
                        location: location.take().filter(|l| !l.trim().is_empty()),
                        start_utc: start,
                        end_utc: end,
                        tzid: tzid.take(),
                        rrule: rrule.take(),
                        exdates: std::mem::take(&mut exdates),
                        recurrence_id: recurrence_id.take(),
                    });
                }
                in_event = false;
            }
            _ if in_event => {
                let Some((key_part, val)) = line.split_once(':') else {
                    continue;
                };
                let mut key_segments = key_part.split(';');
                let key = key_segments.next().unwrap_or(key_part);
                let line_tzid = key_segments
                    .find_map(|p| p.strip_prefix("TZID="))
                    .map(str::to_owned);
                match key {
                    "UID" => uid = Some(val.trim().to_owned()),
                    "SUMMARY" => summary = unescape_ics(val),
                    "LOCATION" => location = Some(unescape_ics(val)),
                    "DTSTART" => {
                        tzid = line_tzid;
                        start_utc = parse_ics_datetime(val.trim(), tzid.as_deref());
                    }
                    "DTEND" => end_utc = parse_ics_datetime(val.trim(), line_tzid.as_deref()),
                    "RRULE" => rrule = Some(val.trim().to_owned()),
                    "EXDATE" => {
                        for item in val.split(',') {
                            if let Some(ts) = parse_ics_datetime(item.trim(), line_tzid.as_deref())
                            {
                                exdates.push(ts);
                            }
                        }
                    }
                    "RECURRENCE-ID" => {
                        recurrence_id = parse_ics_datetime(val.trim(), line_tzid.as_deref());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    let overrides: HashSet<(String, i64)> = raw_events
        .iter()
        .filter_map(|ev| Some((ev.uid.clone()?, ev.recurrence_id?)))
        .collect();

    let mut out = Vec::new();
    for ev in raw_events {
        if let Some(rule) = ev.rrule.as_deref() {
            expand_rrule(&ev, rule, min_ts, max_ts, &overrides, &mut out);
        } else {
            out.push(CalendarEvent {
                summary: ev.summary,
                start_utc: ev.start_utc,
                end_utc: ev.end_utc,
                location: ev.location,
            });
        }
    }
    out
}

fn expand_rrule(
    ev: &RawVEvent,
    rule: &str,
    min_ts: i64,
    max_ts: i64,
    overrides: &HashSet<(String, i64)>,
    out: &mut Vec<CalendarEvent>,
) {
    let mut freq = "";
    let mut interval: u32 = 1;
    let mut count: Option<u32> = None;
    let mut until: Option<i64> = None;
    let mut byday: Vec<Weekday> = Vec::new();

    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k {
            "FREQ" => freq = v,
            "INTERVAL" => interval = v.parse::<u32>().unwrap_or(1).max(1),
            "COUNT" => count = v.parse::<u32>().ok(),
            "UNTIL" => until = parse_ics_datetime(v.trim(), ev.tzid.as_deref()),
            "BYDAY" => {
                for d in v.split(',') {
                    if let Some(wd) = parse_ics_weekday(d.trim()) {
                        byday.push(wd);
                    }
                }
            }
            _ => {}
        }
    }

    let duration = (ev.end_utc - ev.start_utc).max(0);
    let effective_max = until.map_or(max_ts, |u| max_ts.min(u));
    if ev.start_utc > effective_max {
        return;
    }

    let local_ndt = ev
        .tzid
        .as_deref()
        .map(|tz| crate::tz::utc_to_tz_naive(ev.start_utc, tz))
        .unwrap_or_else(|| {
            DateTime::from_timestamp(ev.start_utc, 0)
                .map(|dt| dt.with_timezone(&Local).naive_local())
                .unwrap_or_else(|| Local::now().naive_local())
        });
    let base_date = local_ndt.date();
    let base_time = local_ndt.time();

    let to_utc_ts = |date: NaiveDate| -> Option<i64> {
        let ndt = NaiveDateTime::new(date, base_time);
        if let Some(tz_name) = ev.tzid.as_deref() {
            crate::tz::naive_local_to_utc_ts(ndt, tz_name)
        } else {
            Local
                .from_local_datetime(&ndt)
                .earliest()
                .map(|d| d.timestamp())
        }
    };

    let mut emitted_count: u32 = 0;
    let mut push_if_valid = |occ_ts: i64| -> bool {
        if let Some(u) = until
            && occ_ts > u
        {
            return false;
        }
        emitted_count += 1;
        if let Some(max_c) = count
            && emitted_count > max_c
        {
            return false;
        }
        if occ_ts > max_ts {
            return false;
        }
        let occ_end = occ_ts + duration;
        let is_excluded = ev.exdates.contains(&occ_ts)
            || ev
                .uid
                .as_ref()
                .is_some_and(|id| overrides.contains(&(id.clone(), occ_ts)));
        if !is_excluded && occ_end >= min_ts {
            out.push(CalendarEvent {
                summary: ev.summary.clone(),
                start_utc: occ_ts,
                end_utc: occ_end,
                location: ev.location.clone(),
            });
        }
        true
    };

    const MAX_ITERS: u32 = 5000;
    match freq {
        "DAILY" => {
            for step in 0..MAX_ITERS {
                let Some(date) = base_date.checked_add_days(Days::new(u64::from(step * interval)))
                else {
                    break;
                };
                let Some(ts) = to_utc_ts(date) else { continue };
                if !byday.is_empty() && !byday.contains(&date.weekday()) {
                    continue;
                }
                if !push_if_valid(ts) {
                    break;
                }
            }
        }
        "WEEKLY" => {
            if byday.is_empty() {
                byday.push(base_date.weekday());
            }
            let week_monday =
                base_date - Days::new(u64::from(base_date.weekday().num_days_from_monday()));
            let mut offsets: Vec<u64> = byday
                .iter()
                .map(|w| u64::from(w.num_days_from_monday()))
                .collect();
            offsets.sort_unstable();
            offsets.dedup();

            'outer: for week_idx in 0..MAX_ITERS {
                let Some(cur_monday) =
                    week_monday.checked_add_days(Days::new(u64::from(week_idx * interval) * 7))
                else {
                    break;
                };
                for &off in &offsets {
                    let Some(date) = cur_monday.checked_add_days(Days::new(off)) else {
                        continue;
                    };
                    if date < base_date {
                        continue;
                    }
                    let Some(ts) = to_utc_ts(date) else { continue };
                    if ts < ev.start_utc {
                        continue;
                    }
                    if !push_if_valid(ts) {
                        break 'outer;
                    }
                }
            }
        }
        "MONTHLY" => {
            for step in 0..MAX_ITERS {
                let Some(date) = base_date.checked_add_months(Months::new(step * interval)) else {
                    break;
                };
                let Some(ts) = to_utc_ts(date) else { continue };
                if !push_if_valid(ts) {
                    break;
                }
            }
        }
        "YEARLY" => {
            for step in 0..MAX_ITERS {
                let Some(date) = base_date.checked_add_months(Months::new(step * interval * 12))
                else {
                    break;
                };
                let Some(ts) = to_utc_ts(date) else { continue };
                if !push_if_valid(ts) {
                    break;
                }
            }
        }
        _ => {
            let _ = push_if_valid(ev.start_utc);
        }
    }
}

fn parse_ics_weekday(code: &str) -> Option<Weekday> {
    let suffix = if code.len() >= 2 {
        &code[code.len() - 2..]
    } else {
        code
    };
    match suffix {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn unfold_ics_lines(ics: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in ics.lines() {
        let line = raw.trim_end_matches('\r');
        if let Some(cont) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(prev) = out.last_mut() {
                prev.push_str(cont);
            }
        } else if !line.is_empty() {
            out.push(line.to_owned());
        }
    }
    out
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn parse_ics_datetime(val: &str, tzid: Option<&str>) -> Option<i64> {
    if let Ok(ndt) = NaiveDateTime::parse_from_str(val, "%Y%m%dT%H%M%SZ") {
        return Some(ndt.and_utc().timestamp());
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(val, "%Y%m%dT%H%M%S") {
        if let Some(tz_name) = tzid
            && let Some(ts) = crate::tz::naive_local_to_utc_ts(ndt, tz_name)
        {
            return Some(ts);
        }
        let local_ts = Local
            .from_local_datetime(&ndt)
            .earliest()
            .map(|dt| dt.timestamp());
        return Some(local_ts.unwrap_or_else(|| ndt.and_utc().timestamp()));
    }
    if let Ok(date) = NaiveDate::parse_from_str(val, "%Y%m%d")
        && let Some(ndt) = date.and_hms_opt(0, 0, 0)
    {
        let local_ts = Local
            .from_local_datetime(&ndt)
            .earliest()
            .map(|dt| dt.timestamp());
        return Some(local_ts.unwrap_or_else(|| ndt.and_utc().timestamp()));
    }
    None
}

pub fn spawn_calendar_worker(
    initial_url: String,
    cmd_rx: mpsc::Receiver<CalendarCommand>,
    event_tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::Builder::new()
        .name("calendar-worker".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            let config = Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(10)))
                .build();
            let agent: Agent = config.into();
            let mut url = initial_url.trim().to_owned();
            let mut oauth_cfg = crate::config::Config::load();

            loop {
                if !oauth_cfg.google_oauth_refresh_token.trim().is_empty()
                    && !resolve_google_oauth_credentials(
                        &oauth_cfg.google_oauth_client_id,
                        &oauth_cfg.google_oauth_client_secret,
                    )
                    .0
                    .is_empty()
                {
                    let res = fetch_google_oauth_events(&agent, &oauth_cfg);
                    let _ = event_tx.send(PlatformEvent::CalendarUpdated(res));
                    on_wake();
                } else if !url.is_empty() {
                    let res = fetch_ics(&agent, &url);
                    let _ = event_tx.send(PlatformEvent::CalendarUpdated(res));
                    on_wake();
                } else {
                    let _ = event_tx.send(PlatformEvent::CalendarUpdated(Ok(Vec::new())));
                    on_wake();
                }

                match cmd_rx.recv_timeout(Duration::from_secs(120)) {
                    Ok(CalendarCommand::SetUrl(next)) => {
                        url = next.trim().to_owned();
                    }
                    Ok(CalendarCommand::Refresh) => {
                        oauth_cfg = crate::config::Config::load();
                    }
                    Ok(CalendarCommand::StartGoogleOAuth {
                        client_id,
                        client_secret,
                        redirect_uri,
                    }) => {
                        match run_google_oauth_flow(
                            client_id.trim(),
                            client_secret.trim(),
                            redirect_uri.trim(),
                        ) {
                            Ok((refresh_token, email)) => {
                                oauth_cfg = crate::config::Config::load();
                                oauth_cfg.google_oauth_client_id = client_id.trim().to_owned();
                                oauth_cfg.google_oauth_client_secret =
                                    client_secret.trim().to_owned();
                                oauth_cfg.google_oauth_redirect_uri =
                                    redirect_uri.trim().to_owned();
                                oauth_cfg.google_oauth_refresh_token = refresh_token;
                                if let Some(em) = email {
                                    oauth_cfg.google_oauth_email = em;
                                }
                                let _ = oauth_cfg.save();
                            }
                            Err(err) => {
                                let _ = event_tx.send(PlatformEvent::CalendarUpdated(Err(err)));
                                on_wake();
                            }
                        }
                    }
                    Ok(CalendarCommand::DisconnectGoogleOAuth) => {
                        oauth_cfg = crate::config::Config::load();
                        oauth_cfg.google_oauth_refresh_token.clear();
                        oauth_cfg.google_oauth_email.clear();
                        let _ = oauth_cfg.save();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("spawn calendar worker thread");
}

pub const GOOGLE_SUGGESTED_REDIRECT_URI: &str = "http://127.0.0.1:17425/callback";

pub fn resolve_google_oauth_credentials(client_id: &str, client_secret: &str) -> (String, String) {
    let id = client_id.trim();
    let id = if !id.is_empty() {
        id.to_owned()
    } else if let Ok(v) = std::env::var("LIEBERT_GOOGLE_CLIENT_ID")
        && !v.trim().is_empty()
    {
        v.trim().to_owned()
    } else {
        option_env!("LIEBERT_GOOGLE_CLIENT_ID")
            .unwrap_or("")
            .trim()
            .to_owned()
    };

    let sec = client_secret.trim();
    let sec = if !sec.is_empty() {
        sec.to_owned()
    } else if let Ok(v) = std::env::var("LIEBERT_GOOGLE_CLIENT_SECRET")
        && !v.trim().is_empty()
    {
        v.trim().to_owned()
    } else {
        option_env!("LIEBERT_GOOGLE_CLIENT_SECRET")
            .unwrap_or("")
            .trim()
            .to_owned()
    };

    (id, sec)
}

pub fn run_google_oauth_flow(
    client_id: &str,
    client_secret: &str,
    custom_redirect_uri: &str,
) -> Result<(String, Option<String>), String> {
    use crate::discord::{
        bind_loopback_listeners, extract_oauth_error, generate_pkce_pair,
        parse_loopback_redirect_uri, url_encode, wait_for_oauth_callback,
    };

    let (resolved_id, resolved_sec) = resolve_google_oauth_credentials(client_id, client_secret);
    let client_id = resolved_id.as_str();
    let client_secret = resolved_sec.as_str();
    if client_id.is_empty() {
        return Err("Enter Google OAuth Client ID first".to_owned());
    }

    let (listeners, redirect_uri) = if custom_redirect_uri.trim().is_empty() {
        let (listeners, port) = bind_loopback_listeners("127.0.0.1", 0)?;
        (listeners, format!("http://127.0.0.1:{port}"))
    } else {
        let (host, port, canonical) =
            parse_loopback_redirect_uri(custom_redirect_uri, GOOGLE_SUGGESTED_REDIRECT_URI)?;
        let (listeners, _) = bind_loopback_listeners(&host, port)?;
        (listeners, canonical)
    };

    let (verifier, challenge) = generate_pkce_pair();
    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.readonly%20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.email&access_type=offline&prompt=consent&include_granted_scopes=true&code_challenge={}&code_challenge_method=S256",
        url_encode(client_id),
        url_encode(&redirect_uri),
        url_encode(&challenge),
    );
    crate::updater::open_release_url(&auth_url);

    let code = wait_for_oauth_callback(&listeners, "Google Calendar", Duration::from_secs(120))?;
    drop(listeners);

    let oauth_agent: Agent = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .into();

    let mut form = format!(
        "code={}&client_id={}&redirect_uri={}&code_verifier={}&grant_type=authorization_code",
        url_encode(&code),
        url_encode(client_id),
        url_encode(&redirect_uri),
        url_encode(&verifier),
    );
    if !client_secret.is_empty() {
        form.push_str("&client_secret=");
        form.push_str(&url_encode(client_secret));
    }
    let mut resp = oauth_agent
        .post("https://oauth2.googleapis.com/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.as_str())
        .map_err(|e| format!("Google token exchange failed: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Google token read failed: {e}"))?;
    let val: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| extract_oauth_error(&body, status, "Invalid Google token JSON"))?;
    if status >= 400 {
        return Err(extract_oauth_error(
            &body,
            status,
            "Google rejected token exchange (check Client ID/Secret/Redirect URI)",
        ));
    }
    let refresh_token = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            "Google did not return a refresh_token — revoke prior consent at myaccount.google.com/permissions and retry".to_owned()
        })?;
    let email = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .and_then(|at| fetch_primary_calendar_email(&oauth_agent, at));
    Ok((refresh_token, email))
}

fn fetch_primary_calendar_email(agent: &Agent, access_token: &str) -> Option<String> {
    let mut resp = agent
        .get("https://www.googleapis.com/calendar/v3/calendars/primary")
        .header("Authorization", &format!("Bearer {access_token}"))
        .call()
        .ok()?;
    if resp.status().as_u16() >= 400 {
        return None;
    }
    let body = resp.body_mut().read_to_string().ok()?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    json.get("id")
        .and_then(|v| v.as_str())
        .filter(|s| s.contains('@'))
        .map(str::to_owned)
}

fn fetch_google_oauth_events(
    _agent: &Agent,
    cfg: &crate::config::Config,
) -> Result<Vec<CalendarEvent>, String> {
    use crate::discord::{extract_oauth_error, url_encode};

    let oauth_agent: Agent = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();
    let (cid, csec) = resolve_google_oauth_credentials(
        &cfg.google_oauth_client_id,
        &cfg.google_oauth_client_secret,
    );
    let mut form = format!(
        "client_id={}&refresh_token={}&grant_type=refresh_token",
        url_encode(&cid),
        url_encode(cfg.google_oauth_refresh_token.trim()),
    );
    if !csec.is_empty() {
        form.push_str("&client_secret=");
        form.push_str(&url_encode(&csec));
    }
    let mut tok_resp = oauth_agent
        .post("https://oauth2.googleapis.com/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.as_str())
        .map_err(|e| format!("Google Auth refresh failed: {e}"))?;
    let tok_status = tok_resp.status().as_u16();
    let tok_body = tok_resp.body_mut().read_to_string().unwrap_or_default();
    let tok_json: serde_json::Value = serde_json::from_str(&tok_body)
        .map_err(|_| extract_oauth_error(&tok_body, tok_status, "Invalid Google token response"))?;
    let access_token = tok_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            extract_oauth_error(
                &tok_body,
                tok_status,
                "Google Auth expired — please sign in again",
            )
        })?;

    let now = chrono::Utc::now();
    let time_min = (now - chrono::Duration::days(1)).to_rfc3339();
    let time_max = (now + chrono::Duration::days(14)).to_rfc3339();
    let api_url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/primary/events?singleEvents=true&orderBy=startTime&timeMin={}&timeMax={}",
        url_encode(&time_min),
        url_encode(&time_max),
    );
    let mut ev_resp = oauth_agent
        .get(&api_url)
        .header("Authorization", &format!("Bearer {access_token}"))
        .call()
        .map_err(|e| format!("Google Calendar API failed: {e}"))?;
    let ev_status = ev_resp.status().as_u16();
    let body = ev_resp.body_mut().read_to_string().unwrap_or_default();
    if ev_status >= 400 {
        return Err(extract_oauth_error(
            &body,
            ev_status,
            "Google Calendar API failed",
        ));
    }
    Ok(parse_google_calendar_events_json(&body))
}

pub fn parse_google_calendar_events_json(raw: &str) -> Vec<CalendarEvent> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let title = item
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or("(No title)")
            .to_owned();
        let location = item
            .get("location")
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let parse_dt = |obj: Option<&serde_json::Value>| -> Option<i64> {
            let o = obj?;
            if let Some(dt) = o.get("dateTime").and_then(|v| v.as_str()) {
                return DateTime::parse_from_rfc3339(dt).ok().map(|d| d.timestamp());
            }
            if let Some(d) = o.get("date").and_then(|v| v.as_str()) {
                return NaiveDate::parse_from_str(d, "%Y-%m-%d")
                    .ok()
                    .and_then(|nd| nd.and_hms_opt(0, 0, 0))
                    .and_then(|ndt| {
                        Local
                            .from_local_datetime(&ndt)
                            .single()
                            .map(|l| l.timestamp())
                    });
            }
            None
        };
        let Some(start_utc) = parse_dt(item.get("start")) else {
            continue;
        };
        let end_utc = parse_dt(item.get("end")).unwrap_or(start_utc);
        out.push(CalendarEvent {
            summary: title,
            start_utc,
            end_utc,
            location,
        });
    }
    out.sort_by_key(|e| e.start_utc);
    out
}

fn fetch_ics(agent: &Agent, url: &str) -> Result<Vec<CalendarEvent>, String> {
    const MAX_ICS_BYTES: u64 = 2 * 1024 * 1024;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Invalid URL (must start with https:// or http://)".to_owned());
    }
    let body = agent
        .get(url)
        .header("User-Agent", "LiebertDynamicIsland/0.1")
        .call()
        .map_err(|e| format!("Sync error: {e}"))?
        .body_mut()
        .with_config()
        .limit(MAX_ICS_BYTES)
        .read_to_string()
        .map_err(|e| format!("Read error: {e}"))?;
    let now_utc = chrono::Utc::now().timestamp();
    let min_ts = now_utc - 86_400;
    let max_ts = now_utc + UPCOMING_HORIZON_SECS + 2 * 86_400;
    let mut events = parse_ics_in_range(&body, min_ts, max_ts);
    events.retain(|ev| ev.end_utc.max(ev.start_utc) >= min_ts && ev.start_utc <= max_ts);
    events.sort_by_key(|ev| ev.start_utc);
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar_types::current_week_end_utc;

    #[test]
    fn parse_ics_unfolds_and_unescapes() {
        let sample = "\
BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\n\
DTSTART:20261125T150000Z\r\n\
DTEND:20261125T160000Z\r\n\
SUMMARY:Sprint\\, Review \r\n Part 2\r\n\
LOCATION:Room A\\; Meet\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let events = parse_ics(sample);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Sprint, Review Part 2");
        assert_eq!(events[0].location.as_deref(), Some("Room A; Meet"));
        assert!(events[0].end_utc > events[0].start_utc);
    }

    #[test]
    fn upcoming_events_filters_and_formats_countdown() {
        let events = vec![
            CalendarEvent {
                summary: "Past".to_owned(),
                start_utc: 100,
                end_utc: 200,
                location: None,
            },
            CalendarEvent {
                summary: "Later".to_owned(),
                start_utc: 5000,
                end_utc: 6000,
                location: None,
            },
            CalendarEvent {
                summary: "Soon".to_owned(),
                start_utc: 1300,
                end_utc: 2000,
                location: None,
            },
            CalendarEvent {
                summary: "TooFar".to_owned(),
                start_utc: current_week_end_utc(1000) + 1,
                end_utc: current_week_end_utc(1000) + 3600,
                location: None,
            },
        ];

        let next = upcoming_events(&events, 1000, 5);
        assert_eq!(next.len(), 2);
        assert_eq!(next[0].summary, "Soon");
        assert_eq!(next[1].summary, "Later");
        assert_eq!(format_countdown(1300, 2000, 1000), "In 5m");
        assert_eq!(format_countdown(900, 2000, 1000), "Now");
    }

    #[test]
    fn parse_ics_expands_weekly_rrule_and_respects_exdate() {
        let ics = "\
BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\n\
UID:weekly-1\r\n\
DTSTART;TZID=Asia/Jakarta:20261105T130000\r\n\
DTEND;TZID=Asia/Jakarta:20261105T143000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=TH\r\n\
EXDATE;TZID=Asia/Jakarta:20261119T130000\r\n\
SUMMARY:Sistem Basis Data\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
        let min_ts = parse_ics_datetime("20261118T000000Z", None).unwrap();
        let max_ts = parse_ics_datetime("20261128T000000Z", None).unwrap();
        let events = parse_ics_in_range(ics, min_ts, max_ts);
        // Nov 19 is excluded by EXDATE; Nov 26 13:00 Asia/Jakarta must appear.
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Sistem Basis Data");
        let expected_nov26 = parse_ics_datetime("20261126T130000", Some("Asia/Jakarta")).unwrap();
        assert_eq!(events[0].start_utc, expected_nov26);
    }
}
