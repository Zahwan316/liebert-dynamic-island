use std::process::Command;
use std::sync::atomic::AtomicU64;
#[cfg(any(windows, target_os = "linux"))]
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::Value;

use crate::net::{http_agent, url_encode};
use crate::platform::light::trim_heap;

pub const GENSHIN_MAP_BASE_URL: &str = "https://genshin-impact-map.appsample.com/";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameGuideGame {
    #[default]
    GenshinImpact,
    Valorant,
}

impl GameGuideGame {
    pub const ALL: [Self; 2] = [Self::GenshinImpact, Self::Valorant];

    pub fn label(self) -> &'static str {
        match self {
            Self::GenshinImpact => "Genshin Impact",
            Self::Valorant => "Valorant",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::GenshinImpact => "Interactive Teyvat Map (AppSample)",
            Self::Valorant => "Lineups & Tactical Guides",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GenshinRegionPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub default_markers: &'static str,
    /// Normalized `(x, y)` coordinates in `0.0..=1.0` on the stylized Teyvat mini-map canvas.
    pub map_pos: (f32, f32),
    pub rgb: [u8; 3],
}

pub const GENSHIN_REGIONS: &[GenshinRegionPreset] = &[
    GenshinRegionPreset {
        id: "all",
        label: "Teyvat",
        default_markers: "",
        map_pos: (0.50, 0.48),
        rgb: [110, 195, 255],
    },
    GenshinRegionPreset {
        id: "mondstadt",
        label: "Mondstadt",
        default_markers: "Anemoculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.76, 0.25),
        rgb: [96, 224, 176],
    },
    GenshinRegionPreset {
        id: "dragonspine",
        label: "Dragonspine",
        default_markers: "Crimson Agate,Teleport Waypoint",
        map_pos: (0.78, 0.42),
        rgb: [152, 212, 255],
    },
    GenshinRegionPreset {
        id: "liyue",
        label: "Liyue",
        default_markers: "Geoculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.64, 0.56),
        rgb: [236, 184, 92],
    },
    GenshinRegionPreset {
        id: "chasm",
        label: "The Chasm",
        default_markers: "Lumenspar,Teleport Waypoint",
        map_pos: (0.53, 0.67),
        rgb: [214, 146, 92],
    },
    GenshinRegionPreset {
        id: "inazuma",
        label: "Inazuma",
        default_markers: "Electroculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.86, 0.78),
        rgb: [188, 134, 252],
    },
    GenshinRegionPreset {
        id: "enkanomiya",
        label: "Enkanomiya",
        default_markers: "Key Sigil,Teleport Waypoint",
        map_pos: (0.88, 0.90),
        rgb: [128, 160, 240],
    },
    GenshinRegionPreset {
        id: "sumeru",
        label: "Sumeru",
        default_markers: "Dendroculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.41, 0.58),
        rgb: [134, 214, 114],
    },
    GenshinRegionPreset {
        id: "fontaine",
        label: "Fontaine",
        default_markers: "Hydroculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.37, 0.31),
        rgb: [92, 180, 252],
    },
    GenshinRegionPreset {
        id: "natlan",
        label: "Natlan",
        default_markers: "Pyroculus,Statue of The Seven,Teleport Waypoint",
        map_pos: (0.17, 0.56),
        rgb: [242, 112, 92],
    },
];

pub const GENSHIN_MARKER_CHIPS: &[(&str, &str)] = &[
    ("All Map", ""),
    (
        "Oculi",
        "Anemoculus,Geoculus,Electroculus,Dendroculus,Hydroculus,Pyroculus",
    ),
    ("Waypoints", "Statue of The Seven,Teleport Waypoint"),
    ("Chests", "Luxurious Chest,Precious Chest,Remarkable Chest"),
    ("Seelie", "Seelie"),
    ("Domains", "Domain"),
    ("Bosses", "Boss"),
];

pub fn build_genshin_map_url(region_idx: usize, marker_query: &str) -> String {
    let trimmed = marker_query.trim();
    let names = if !trimmed.is_empty() {
        trimmed
    } else {
        GENSHIN_REGIONS
            .get(region_idx)
            .map(|r| r.default_markers)
            .unwrap_or("")
    };
    if names.is_empty() {
        GENSHIN_MAP_BASE_URL.to_owned()
    } else {
        format!(
            "{GENSHIN_MAP_BASE_URL}location/?names={}",
            url_encode(names)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValorantSearchSource {
    #[default]
    YouTube,
    Web,
}

impl ValorantSearchSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Web => "Web",
        }
    }
}

pub const VALORANT_AGENTS: &[&str] = &[
    "Any Agent",
    "Sova",
    "Viper",
    "Killjoy",
    "Brimstone",
    "Gekko",
    "Cypher",
    "Fade",
    "KAYO",
    "Tejo",
    "Deadlock",
    "Omen",
    "Astra",
    "Breach",
    "Clove",
    "Harbor",
    "Vyse",
    "Yoru",
    "Phoenix",
    "Raze",
    "Sage",
    "Skye",
];

pub const VALORANT_MAPS: &[&str] = &[
    "Any Map", "Ascent", "Bind", "Haven", "Split", "Lotus", "Sunset", "Abyss", "Icebox", "Breeze",
    "Fracture", "Pearl", "Corrode", "Summit",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValorantGuideResult {
    pub title: String,
    pub subtitle: String,
    pub source_label: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct ValorantSearchOutcome {
    pub query_id: u64,
    pub results: Vec<ValorantGuideResult>,
    pub fallback_url: String,
    pub error: Option<String>,
}

pub fn build_valorant_fallback_url(
    source: ValorantSearchSource,
    agent: &str,
    map: &str,
    query: &str,
) -> String {
    match source {
        ValorantSearchSource::YouTube => {
            let q = compose_valorant_search_terms(agent, map, query, true);
            format!(
                "https://www.youtube.com/results?search_query={}",
                url_encode(&q)
            )
        }
        ValorantSearchSource::Web => {
            let clean_agent = (agent != "Any Agent").then_some(agent);
            let clean_map = (map != "Any Map").then_some(map);
            match (clean_map, clean_agent) {
                (Some(m), Some(a)) => format!(
                    "https://lineupsvalorant.com/?map={}&agent={}",
                    url_encode(m),
                    url_encode(a)
                ),
                (Some(m), None) => {
                    format!("https://lineupsvalorant.com/?map={}", url_encode(m))
                }
                (None, Some(a)) => {
                    format!("https://lineupsvalorant.com/?agent={}", url_encode(a))
                }
                (None, None) => {
                    let q = compose_valorant_search_terms(agent, map, query, false);
                    format!("https://lineupsvalorant.com/search?q={}", url_encode(&q))
                }
            }
        }
    }
}

fn compose_valorant_search_terms(
    agent: &str,
    map: &str,
    query: &str,
    include_lineup_suffix: bool,
) -> String {
    let mut parts = Vec::new();
    if agent != "Any Agent"
        && !query
            .to_ascii_lowercase()
            .contains(&agent.to_ascii_lowercase())
    {
        parts.push(agent.to_owned());
    }
    if map != "Any Map"
        && !query
            .to_ascii_lowercase()
            .contains(&map.to_ascii_lowercase())
    {
        parts.push(map.to_owned());
    }
    let trimmed = query.trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_owned());
    }
    if include_lineup_suffix {
        let joined_lc = parts.join(" ").to_ascii_lowercase();
        if !joined_lc.contains("valorant") {
            parts.push("valorant".to_owned());
        }
        if !joined_lc.contains("lineup") && !joined_lc.contains("setup") {
            parts.push("lineup".to_owned());
        }
    }
    if parts.is_empty() {
        "valorant lineup guide".to_owned()
    } else {
        parts.join(" ")
    }
}

pub fn spawn_valorant_search(
    query_id: u64,
    source: ValorantSearchSource,
    agent: String,
    map: String,
    query: String,
    tx: mpsc::Sender<ValorantSearchOutcome>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::Builder::new()
        .name("valorant-guide-search".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            let outcome = run_valorant_search(query_id, source, &agent, &map, &query);
            trim_heap();
            let _ = tx.send(outcome);
            on_wake();
        })
        .expect("spawn valorant guide search thread");
}

fn run_valorant_search(
    query_id: u64,
    source: ValorantSearchSource,
    agent: &str,
    map: &str,
    query: &str,
) -> ValorantSearchOutcome {
    let fallback_url = build_valorant_fallback_url(source, agent, map, query);
    let res = match source {
        ValorantSearchSource::YouTube => fetch_youtube_lineups(agent, map, query),
        ValorantSearchSource::Web => fetch_web_lineups(agent, map, query),
    };
    match res {
        Ok(results) => ValorantSearchOutcome {
            query_id,
            results,
            fallback_url,
            error: None,
        },
        Err(err) => ValorantSearchOutcome {
            query_id,
            results: Vec::new(),
            fallback_url,
            error: Some(err),
        },
    }
}

fn fetch_youtube_lineups(
    agent: &str,
    map: &str,
    query: &str,
) -> Result<Vec<ValorantGuideResult>, String> {
    let q = compose_valorant_search_terms(agent, map, query, true);
    let url = format!(
        "https://www.youtube.com/results?search_query={}",
        url_encode(&q)
    );
    let mut resp = http_agent()
        .get(&url)
        .header("User-Agent", BROWSER_USER_AGENT)
        .header("Accept-Language", "en-US,en;q=0.9")
        .config()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .call()
        .map_err(|e| format!("YouTube search failed: {e}"))?;
    let html = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("YouTube response error: {e}"))?;
    Ok(parse_youtube_search_html(&html, 14))
}

fn extract_yt_runs_text(val: &Value) -> String {
    if let Some(simple) = val.get("simpleText").and_then(Value::as_str) {
        return simple.trim().to_owned();
    }
    if let Some(runs) = val.get("runs").and_then(Value::as_array) {
        let mut out = String::new();
        for run in runs {
            if let Some(t) = run.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
        return out.trim().to_owned();
    }
    String::new()
}

fn collect_yt_video_renderers(
    val: &Value,
    out: &mut Vec<ValorantGuideResult>,
    seen: &mut std::collections::HashSet<String>,
    limit: usize,
) {
    if out.len() >= limit {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer")
                && let Some(vid) = vr.get("videoId").and_then(Value::as_str)
                && !vid.is_empty()
                && seen.insert(vid.to_owned())
            {
                let title = vr
                    .get("title")
                    .map(extract_yt_runs_text)
                    .unwrap_or_default();
                if !title.is_empty() {
                    let channel = vr
                        .get("ownerText")
                        .or_else(|| vr.get("longBylineText"))
                        .map(extract_yt_runs_text)
                        .unwrap_or_default();
                    let duration = vr
                        .get("lengthText")
                        .map(extract_yt_runs_text)
                        .unwrap_or_default();
                    let views = vr
                        .get("shortViewCountText")
                        .map(extract_yt_runs_text)
                        .unwrap_or_default();
                    let mut meta = Vec::new();
                    if !channel.is_empty() {
                        meta.push(channel);
                    }
                    if !duration.is_empty() {
                        meta.push(duration);
                    }
                    if !views.is_empty() {
                        meta.push(views);
                    }
                    out.push(ValorantGuideResult {
                        title,
                        subtitle: if meta.is_empty() {
                            "YouTube Video".to_owned()
                        } else {
                            meta.join(" · ")
                        },
                        source_label: "YouTube".to_owned(),
                        url: format!("https://www.youtube.com/watch?v={vid}"),
                    });
                }
            }
            for child in map.values() {
                if out.len() >= limit {
                    break;
                }
                collect_yt_video_renderers(child, out, seen, limit);
            }
        }
        Value::Array(items) => {
            for item in items {
                if out.len() >= limit {
                    break;
                }
                collect_yt_video_renderers(item, out, seen, limit);
            }
        }
        _ => {}
    }
}

pub fn parse_youtube_search_html(html: &str, limit: usize) -> Vec<ValorantGuideResult> {
    let marker = "var ytInitialData = ";
    let Some(start_idx) = html.find(marker) else {
        return Vec::new();
    };
    let json_tail = &html[start_idx + marker.len()..];
    let Some(end_idx) = json_tail.find(";</script>") else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&json_tail[..end_idx]) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    let mut seen = std::collections::HashSet::new();
    collect_yt_video_renderers(&parsed, &mut results, &mut seen, limit);
    results
}

fn infer_agent_and_map<'a>(
    agent: &'a str,
    map: &'a str,
    query: &str,
) -> (Option<&'a str>, Option<&'a str>) {
    let q_lc = query.to_ascii_lowercase();
    let picked_agent = if agent != "Any Agent" {
        Some(agent)
    } else {
        VALORANT_AGENTS
            .iter()
            .skip(1)
            .copied()
            .find(|a| q_lc.contains(&a.to_ascii_lowercase()))
    };
    let picked_map = if map != "Any Map" {
        Some(map)
    } else {
        VALORANT_MAPS
            .iter()
            .skip(1)
            .copied()
            .find(|m| q_lc.contains(&m.to_ascii_lowercase()))
    };
    (picked_agent, picked_map)
}

fn fetch_web_lineups(
    agent: &str,
    map: &str,
    query: &str,
) -> Result<Vec<ValorantGuideResult>, String> {
    let (inferred_agent, inferred_map) = infer_agent_and_map(agent, map, query);
    let mut results = Vec::new();

    let lv_url = match (inferred_map, inferred_agent) {
        (Some(m), Some(a)) => Some(format!(
            "https://lineupsvalorant.com/?map={}&agent={}",
            url_encode(m),
            url_encode(a)
        )),
        (Some(m), None) => Some(format!(
            "https://lineupsvalorant.com/?map={}",
            url_encode(m)
        )),
        (None, Some(a)) => Some(format!(
            "https://lineupsvalorant.com/?agent={}",
            url_encode(a)
        )),
        (None, None) => None,
    };

    if let Some(url) = lv_url
        && let Ok(mut resp) = http_agent()
            .get(&url)
            .header("User-Agent", BROWSER_USER_AGENT)
            .config()
            .timeout_global(Some(Duration::from_secs(7)))
            .build()
            .call()
        && let Ok(html) = resp.body_mut().read_to_string()
    {
        let mut parsed = parse_lineups_valorant_html(&html);
        // Rank/filter by any additional non-agent/non-map keywords typed by the user.
        let extra_tokens: Vec<String> = query
            .split_whitespace()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| {
                !t.is_empty()
                    && inferred_agent.is_none_or(|a| !a.eq_ignore_ascii_case(t))
                    && inferred_map.is_none_or(|m| !m.eq_ignore_ascii_case(t))
                    && !matches!(t.as_str(), "valorant" | "lineup" | "lineups" | "guide")
            })
            .collect();
        if !extra_tokens.is_empty() {
            parsed.sort_by_key(|item| {
                let hay = format!("{} {}", item.title, item.subtitle).to_ascii_lowercase();
                let matches = extra_tokens
                    .iter()
                    .filter(|tok| hay.contains(tok.as_str()))
                    .count();
                std::cmp::Reverse(matches)
            });
        }
        results.extend(parsed.into_iter().take(12));
    }

    if results.is_empty() {
        let search_q = compose_valorant_search_terms(agent, map, query, false);
        let fandom_url = format!(
            "https://valorant.fandom.com/api.php?action=query&list=search&srsearch={}&format=json&srlimit=8",
            url_encode(&search_q)
        );
        if let Ok(mut resp) = http_agent()
            .get(&fandom_url)
            .header(
                "User-Agent",
                concat!("LiebertDynamicIsland/", env!("CARGO_PKG_VERSION")),
            )
            .config()
            .timeout_global(Some(Duration::from_secs(6)))
            .build()
            .call()
            && let Ok(raw) = resp.body_mut().read_to_string()
        {
            results.extend(parse_fandom_search_json(&raw));
        }
    }

    Ok(results)
}

fn extract_tag_text(slice: &str, open_pat: &str, close_pat: &str) -> Option<String> {
    let idx = slice.find(open_pat)?;
    let rest = &slice[idx + open_pat.len()..];
    let gt = rest.find('>')?;
    let body = &rest[gt + 1..];
    let end = body.find(close_pat)?;
    Some(strip_basic_html(&body[..end]))
}

fn extract_attr_value(slice: &str, attr_prefix: &str) -> Option<String> {
    let idx = slice.find(attr_prefix)?;
    let rest = &slice[idx + attr_prefix.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].trim().to_owned())
}

fn strip_basic_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse_lineups_valorant_html(html: &str) -> Vec<ValorantGuideResult> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    let marker = "class=\"lineup-box\"";
    while let Some(rel) = html[cursor..].find(marker) {
        let start = cursor + rel;
        let next_rel = html[start + marker.len()..].find(marker);
        let end = next_rel
            .map(|n| start + marker.len() + n)
            .unwrap_or_else(|| (start + 2400).min(html.len()));
        let block = &html[start..end];
        cursor = start + marker.len();

        let Some(id) = extract_attr_value(block, "data-id=\"") else {
            continue;
        };
        let is_setup = block.contains("data-type=\"setup\"") || block.contains("open_setup(");
        let Some(title) = extract_tag_text(block, "class=\"lineup-box-title\"", "</span>") else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let agent =
            extract_attr_value(block, "class=\"lineup-box-agent\" alt=\"").unwrap_or_default();
        let pos =
            extract_tag_text(block, "class=\"lineup-box-position\"", "</span>").unwrap_or_default();
        let mut meta = Vec::new();
        if !agent.is_empty() {
            meta.push(agent);
        }
        if !pos.is_empty() {
            meta.push(pos);
        }
        let url = if is_setup {
            format!("https://lineupsvalorant.com/?setup={id}")
        } else {
            format!("https://lineupsvalorant.com/?id={id}")
        };
        out.push(ValorantGuideResult {
            title,
            subtitle: if meta.is_empty() {
                "LineupsValorant Guide".to_owned()
            } else {
                meta.join(" · ")
            },
            source_label: "LineupsValorant".to_owned(),
            url,
        });
        if out.len() >= 24 {
            break;
        }
    }
    out
}

pub fn parse_fandom_search_json(raw: &str) -> Vec<ValorantGuideResult> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("query")
        .and_then(|q| q.get("search"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let title = item.get("title").and_then(Value::as_str)?.trim();
            if title.is_empty() {
                return None;
            }
            let snippet = item
                .get("snippet")
                .and_then(Value::as_str)
                .map(strip_basic_html)
                .unwrap_or_default();
            Some(ValorantGuideResult {
                title: title.to_owned(),
                subtitle: if snippet.is_empty() {
                    "Valorant Wiki Guide".to_owned()
                } else {
                    snippet
                },
                source_label: "Web".to_owned(),
                url: format!(
                    "https://valorant.fandom.com/wiki/{}",
                    url_encode(&title.replace(' ', "_"))
                ),
            })
        })
        .collect()
}

/// Screen-space rectangle used to dock a Chromium `--app=` window under the expanded card header.
/// Physical pixels drive Win32/z-order alignment; logical units drive Chromium flags and
/// compositor IPC (Hyprland moves/resizes in layout coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideBrowserPlacement {
    pub x_px: i32,
    pub y_px: i32,
    pub width_px: u32,
    pub height_px: u32,
    pub x_logical: f32,
    pub y_logical: f32,
    pub width_logical: f32,
    pub height_logical: f32,
}

/// Handle for the guide's browser tab. Closing it also dismisses the attached window.
#[derive(Debug)]
pub struct GuideBrowserSession {
    url: String,
    pid: Option<u32>,
    #[cfg_attr(not(windows), allow(dead_code))]
    window: Arc<AtomicU64>,
}

impl GuideBrowserSession {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn close(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::{LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
            let hwnd = self.window.load(Ordering::Relaxed);
            if hwnd != 0 {
                unsafe {
                    let _ = PostMessageW(
                        Some(windows::Win32::Foundation::HWND(
                            hwnd as *mut std::ffi::c_void,
                        )),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            } else if let Some(pid) = self.pid {
                let pid_arg = pid.to_string();
                let _ = Command::new("taskkill")
                    .args(["/PID", pid_arg.as_str(), "/T", "/F"])
                    .spawn();
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(pid) = self.pid {
            unsafe {
                libc::kill(pid as i32, libc::SIGTERM);
            }
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        let _ = self.pid;
    }
}

#[cfg(windows)]
fn find_browser_window(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;
    struct Search {
        pid: u32,
        found: u64,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Search) };
        let mut owner = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
        }
        if owner == ctx.pid
            && unsafe { IsWindowVisible(hwnd).as_bool() }
            && unsafe { GetWindowTextLengthW(hwnd) } > 0
        {
            ctx.found = hwnd.0 as u64;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Search { pid, found: 0 };
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut ctx as *mut Search as isize)) };
    (ctx.found != 0).then_some(ctx.found)
}

#[cfg(windows)]
fn track_browser_window(
    pid: u32,
    placement: Option<GuideBrowserPlacement>,
    window: Arc<AtomicU64>,
) {
    std::thread::spawn(move || {
        for _ in 0..20 {
            if let Some(hwnd) = find_browser_window(pid) {
                window.store(hwnd, Ordering::Relaxed);
                if let Some(p) = placement {
                    use windows::Win32::Foundation::HWND;
                    use windows::Win32::UI::WindowsAndMessaging::{
                        HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
                    };
                    unsafe {
                        let _ = SetWindowPos(
                            HWND(hwnd as *mut std::ffi::c_void),
                            Some(HWND_TOPMOST),
                            p.x_px,
                            p.y_px,
                            p.width_px as i32,
                            p.height_px as i32,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

/// Raises the docked browser above the always-on-top Island on X11. Wayland has no protocol
/// for stacking a foreign client above a layer-shell surface, so there the flags stay
/// best-effort (the compositor decides placement).
#[cfg(target_os = "linux")]
fn track_browser_window_x11(pid: u32, window: Arc<AtomicU64>) {
    std::thread::spawn(move || {
        // Under Wayland the X connection only reaches XWayland clients, and raising them
        // cannot reorder a native layer-shell surface. The compositor path handles that.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return;
        }
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{
            AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask,
            StackMode,
        };
        for _ in 0..30 {
            let Ok((conn, screen_num)) = x11rb::connect(None) else {
                return;
            };
            let root = match conn.setup().roots.get(screen_num) {
                Some(screen) => screen.root,
                None => return,
            };
            let atom = |name: &[u8]| {
                conn.intern_atom(false, name)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .map(|reply| reply.atom)
            };
            let (Some(atom_pid), Some(atom_state), Some(atom_above)) = (
                atom(b"_NET_WM_PID"),
                atom(b"_NET_WM_STATE"),
                atom(b"_NET_WM_STATE_ABOVE"),
            ) else {
                return;
            };
            let tree = match conn.query_tree(root) {
                Ok(cookie) => match cookie.reply() {
                    Ok(reply) => reply,
                    Err(_) => return,
                },
                Err(_) => return,
            };
            for win in tree.children {
                let prop = match conn.get_property(false, win, atom_pid, AtomEnum::CARDINAL, 0, 1) {
                    Ok(cookie) => match cookie.reply() {
                        Ok(prop) => prop,
                        Err(_) => continue,
                    },
                    Err(_) => continue,
                };
                if prop.value32().and_then(|mut it| it.next()) != Some(pid) {
                    continue;
                }
                window.store(u64::from(win), Ordering::Relaxed);
                // EWMH state request plus a direct restack: both are ignored harmlessly by
                // compositors that manage this themselves.
                let event =
                    ClientMessageEvent::new(32, win, atom_state, [1u32, atom_above, 0, 1, 0]);
                let _ = conn.send_event(
                    false,
                    root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    event,
                );
                let _ = conn
                    .configure_window(win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
                let _ = conn.flush();
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

/// Isolated Chromium profile so the docked tab always runs as its own process. That keeps
/// pid/window tracking and the Close button reliable even when the user already has a
/// browser open, and it stops the guide window from being folded into their main session.
fn guide_profile_dir() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        if let Ok(base) = std::env::var("LocalAppData") {
            return std::path::PathBuf::from(base).join("LiebertDynamicIsland/guide-browser");
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(base) = std::env::var("XDG_CACHE_HOME") {
            return std::path::PathBuf::from(base).join("liebert-dynamic-island/guide-browser");
        }
        if let Ok(home) = std::env::var("HOME") {
            return std::path::PathBuf::from(home)
                .join(".cache/liebert-dynamic-island/guide-browser");
        }
    }
    std::env::temp_dir().join("liebert-dynamic-island-guide-browser")
}

/// Opens `url` in a borderless Chromium/Edge `--app=` window docked at `placement` so the
/// interactive map/guide behaves like a tab inside the expanded Island instead of a
/// free-floating window. Falls back to the system default browser when no Chromium binary
/// is available. On Wayland the compositor owns window placement, so the flags are best-effort.
pub fn open_embedded_app_window(
    url: &str,
    placement: Option<GuideBrowserPlacement>,
) -> Option<GuideBrowserSession> {
    let profile = guide_profile_dir().to_string_lossy().into_owned();
    let mut args = vec![
        format!("--app={url}"),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
        format!("--user-data-dir={profile}"),
    ];
    if let Some(p) = placement {
        args.push(format!(
            "--window-size={},{}",
            p.width_logical.round().max(1.0),
            p.height_logical.round().max(1.0)
        ));
        args.push(format!(
            "--window-position={},{}",
            p.x_logical.round(),
            p.y_logical.round()
        ));
    } else {
        args.push("--window-size=980,700".to_owned());
    }
    let window = Arc::new(AtomicU64::new(0));

    #[cfg(windows)]
    {
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        for env_key in ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"] {
            if let Ok(base) = std::env::var(env_key) {
                let b = std::path::PathBuf::from(base);
                candidates.push(b.join("Microsoft/Edge/Application/msedge.exe"));
                candidates.push(b.join("Google/Chrome/Application/chrome.exe"));
                candidates.push(b.join("BraveSoftware/Brave-Browser/Application/brave.exe"));
            }
        }
        for bin in ["msedge.exe", "chrome.exe", "brave.exe"] {
            candidates.push(std::path::PathBuf::from(bin));
        }
        for exe in candidates {
            if exe.is_absolute() && !exe.is_file() {
                continue;
            }
            if let Ok(child) = Command::new(&exe).args(&args).spawn() {
                let pid = child.id();
                track_browser_window(pid, placement, window.clone());
                return Some(GuideBrowserSession {
                    url: url.to_owned(),
                    pid: Some(pid),
                    window,
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for bin in [
            "chromium",
            "chromium-browser",
            "google-chrome",
            "google-chrome-stable",
            "brave",
            "brave-browser",
            "microsoft-edge",
            "vivaldi",
        ] {
            if let Ok(child) = Command::new(bin).args(&args).spawn() {
                let pid = child.id();
                if let Some(p) = placement {
                    // Hyprland can float/pin another client by pid; other compositors ignore
                    // this and keep the Chromium-provided geometry.
                    crate::platform::dock_guide_browser(
                        pid,
                        p.x_logical,
                        p.y_logical,
                        p.width_logical,
                        p.height_logical,
                    );
                }
                track_browser_window_x11(pid, window.clone());
                return Some(GuideBrowserSession {
                    url: url.to_owned(),
                    pid: Some(pid),
                    window,
                });
            }
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (args, window);

    open_external_url(url);
    None
}

pub fn open_external_url(url: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, PCWSTR, w};
        let target = HSTRING::from(url);
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = url;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_genshin_appsample_urls_from_region_or_custom_marker() {
        assert_eq!(build_genshin_map_url(0, ""), GENSHIN_MAP_BASE_URL);
        assert_eq!(
            build_genshin_map_url(1, ""),
            "https://genshin-impact-map.appsample.com/location/?names=Anemoculus%2CStatue%20of%20The%20Seven%2CTeleport%20Waypoint"
        );
        assert_eq!(
            build_genshin_map_url(1, "Luxurious Chest"),
            "https://genshin-impact-map.appsample.com/location/?names=Luxurious%20Chest"
        );
    }

    #[test]
    fn parses_youtube_search_initial_data_json() {
        let html = r#"<html><script>var ytInitialData = {"contents":{"twoColumnSearchResultsRenderer":{"primaryContents":{"sectionListRenderer":{"contents":[{"itemSectionRenderer":{"contents":[{"videoRenderer":{"videoId":"abc123XYZ","title":{"runs":[{"text":"Sova Ascent A Recon Lineups"}]},"ownerText":{"runs":[{"text":"Lineups Guide"}]},"lengthText":{"simpleText":"5:43"},"shortViewCountText":{"simpleText":"12K views"}}}]}}]}}}}};</script></html>"#;
        let items = parse_youtube_search_html(html, 5);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Sova Ascent A Recon Lineups");
        assert_eq!(items[0].url, "https://www.youtube.com/watch?v=abc123XYZ");
        assert_eq!(items[0].subtitle, "Lineups Guide · 5:43 · 12K views");
    }

    #[test]
    fn parses_lineups_valorant_cards() {
        let html = r#"
        <div class="lineup-box" data-id="15" onclick="open_lineup(15)">
            <img class="lineup-box-agent" alt="Sova" src="/static/agents/Sova.webp">
            <div class="lineup-box-text">
                <span class="lineup-box-title">Reveal all of A Site</span>
                <span class="lineup-box-position">From <a href="/?map=Ascent">A Lobby</a> to <a href="/?map=Ascent">A Site</a></span>
            </div>
        </div>
        "#;
        let items = parse_lineups_valorant_html(html);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Reveal all of A Site");
        assert_eq!(items[0].url, "https://lineupsvalorant.com/?id=15");
        assert!(items[0].subtitle.contains("Sova"));
        assert!(items[0].subtitle.contains("A Lobby"));
    }

    #[test]
    fn infers_valorant_agent_and_map_for_web_fallback_urls() {
        assert_eq!(
            build_valorant_fallback_url(ValorantSearchSource::Web, "Sova", "Ascent", ""),
            "https://lineupsvalorant.com/?map=Ascent&agent=Sova"
        );
        assert!(
            build_valorant_fallback_url(
                ValorantSearchSource::YouTube,
                "Viper",
                "Bind",
                "post plant"
            )
            .contains("youtube.com/results?search_query=")
        );
    }
}
