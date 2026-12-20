use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ureq::Agent;

use crate::config::LyricSource;
use crate::platform::PlatformEvent;

const MAX_RAW_LYRICS_CACHE: usize = 6;
const MAX_ENRICHED_LYRICS_CACHE: usize = 6;

/// FIFO cache: the worker lives for the whole process, so lyric text must not accumulate forever.
struct BoundedCache<K: Clone + Eq + Hash, V> {
    limit: usize,
    values: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K: Clone + Eq + Hash, V> BoundedCache<K, V> {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            values: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.values.get(key)
    }

    fn insert(&mut self, key: K, value: V) {
        if !self.values.contains_key(&key) {
            self.order.push_back(key.clone());
        }
        self.values.insert(key, value);
        while self.order.len() > self.limit {
            if let Some(oldest) = self.order.pop_front() {
                self.values.remove(&oldest);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricWord {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
    pub words: Vec<LyricWord>,
    pub romaji: Option<String>,
    pub translation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlainLyricLine {
    pub text: String,
    pub romaji: Option<String>,
    pub translation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricsData {
    Loading,
    Synced(Arc<[LyricLine]>),
    Plain(Arc<[PlainLyricLine]>),
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsRequest {
    pub artist: String,
    pub title: String,
    pub duration_secs: Option<u64>,
    pub translate_lang: Option<String>,
    pub need_romaji: bool,
    #[serde(default)]
    pub source: LyricSource,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveKaraoke<'a> {
    pub line_index: usize,
    pub text: &'a str,
    pub progress: f32,
    pub next_text: Option<&'a str>,
    pub romaji: Option<&'a str>,
    pub translation: Option<&'a str>,
    pub next_romaji: Option<&'a str>,
    pub next_translation: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibResponse {
    artist_name: Option<String>,
    track_name: Option<String>,
    duration: Option<f64>,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    type RawEntry = (u64, Option<(String, Vec<LyricWord>)>);
    let mut entries: Vec<RawEntry> = Vec::new();
    for raw_line in lrc.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end_idx) = stripped.find(']') else {
                break;
            };
            let tag = &stripped[..end_idx];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                timestamps.push(ms);
            }
            rest = stripped[end_idx + 1..].trim_start();
        }
        if timestamps.is_empty() {
            continue;
        }
        let parsed = parse_inline_words(rest);
        let payload = if parsed.0.is_empty() {
            None
        } else {
            Some(parsed)
        };
        for time_ms in timestamps {
            entries.push((time_ms, payload.clone()));
        }
    }
    entries.sort_by_key(|(time_ms, _)| *time_ms);

    let mut out: Vec<LyricLine> = Vec::new();
    for (time_ms, payload) in entries {
        if let Some((text, words)) = payload {
            out.push(LyricLine {
                time_ms,
                end_ms: None,
                text,
                words,
                romaji: None,
                translation: None,
            });
        } else if let Some(prev) = out.last_mut()
            && prev.end_ms.is_none()
            && time_ms > prev.time_ms
        {
            prev.end_ms = Some(time_ms);
        }
    }
    out
}

fn parse_inline_words(raw: &str) -> (String, Vec<LyricWord>) {
    let mut clean = String::with_capacity(raw.len());
    let mut words = Vec::new();
    let mut current_time: Option<u64> = None;
    let mut current_seg = String::new();
    let mut rest = raw.trim();

    while let Some(open) = rest.find('<') {
        let before = &rest[..open];
        if !before.is_empty() {
            clean.push_str(before);
            current_seg.push_str(before);
        }
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('>') else {
            clean.push_str(&rest[open..]);
            current_seg.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let tag = &after_open[..close];
        if let Some(ms) = parse_lrc_timestamp(tag) {
            if let Some(t) = current_time.take()
                && !current_seg.trim().is_empty()
            {
                words.push(LyricWord {
                    time_ms: t,
                    text: current_seg.clone(),
                });
            }
            current_seg.clear();
            current_time = Some(ms);
        } else {
            let literal = &rest[open..=open + 1 + close];
            clean.push_str(literal);
            current_seg.push_str(literal);
        }
        rest = &after_open[close + 1..];
    }

    if !rest.is_empty() {
        clean.push_str(rest);
        current_seg.push_str(rest);
    }
    if let Some(t) = current_time
        && !current_seg.trim().is_empty()
    {
        words.push(LyricWord {
            time_ms: t,
            text: current_seg,
        });
    }

    (clean.trim().to_owned(), words)
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (mins_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = mins_str.trim().parse().ok()?;
    let (secs_str, frac_str) = match sec_part.split_once('.') {
        Some((s, f)) => (s, f),
        None => (sec_part, "0"),
    };
    let secs: u64 = secs_str.trim().parse().ok()?;
    let frac_digits = frac_str.trim();
    let ms: u64 = match frac_digits.len() {
        0 => 0,
        1 => frac_digits.parse::<u64>().ok()? * 100,
        2 => frac_digits.parse::<u64>().ok()? * 10,
        _ => frac_digits[..3].parse::<u64>().ok()?,
    };
    Some((mins * 60 + secs) * 1000 + ms)
}

pub fn active_karaoke(data: &LyricsData, position_ms: u64) -> Option<ActiveKaraoke<'_>> {
    match data {
        LyricsData::Synced(lines) if !lines.is_empty() => {
            let next_idx = lines.partition_point(|l| l.time_ms <= position_ms);
            if next_idx == 0 {
                let first = &lines[0];
                let next_line = lines.get(1);
                return Some(ActiveKaraoke {
                    line_index: 0,
                    text: first.text.as_str(),
                    progress: 0.0,
                    next_text: next_line.map(|l| l.text.as_str()),
                    romaji: first.romaji.as_deref(),
                    translation: first.translation.as_deref(),
                    next_romaji: next_line.and_then(|l| l.romaji.as_deref()),
                    next_translation: next_line.and_then(|l| l.translation.as_deref()),
                });
            }
            let curr_idx = next_idx - 1;
            let curr = &lines[curr_idx];
            let next_line = lines.get(next_idx);
            let next_ms = next_line
                .map(|l| l.time_ms)
                .unwrap_or_else(|| curr.time_ms.saturating_add(4000));
            let effective_end_ms = match curr.end_ms {
                Some(end) if end > curr.time_ms => end.min(next_ms),
                _ => {
                    if next_ms.saturating_sub(curr.time_ms) > 10_000 {
                        curr.time_ms.saturating_add(7000)
                    } else {
                        next_ms
                    }
                }
            };
            let progress = compute_line_progress(curr, position_ms, effective_end_ms);
            Some(ActiveKaraoke {
                line_index: curr_idx,
                text: curr.text.as_str(),
                progress,
                next_text: next_line.map(|l| l.text.as_str()),
                romaji: curr.romaji.as_deref(),
                translation: curr.translation.as_deref(),
                next_romaji: next_line.and_then(|l| l.romaji.as_deref()),
                next_translation: next_line.and_then(|l| l.translation.as_deref()),
            })
        }
        LyricsData::Plain(lines) => lines.first().map(|first| {
            let next_line = lines.get(1);
            ActiveKaraoke {
                line_index: 0,
                text: first.text.as_str(),
                progress: 1.0,
                next_text: next_line.map(|l| l.text.as_str()),
                romaji: first.romaji.as_deref(),
                translation: first.translation.as_deref(),
                next_romaji: next_line.and_then(|l| l.romaji.as_deref()),
                next_translation: next_line.and_then(|l| l.translation.as_deref()),
            }
        }),
        _ => None,
    }
}

fn compute_line_progress(curr: &LyricLine, pos_ms: u64, next_line_ms: u64) -> f32 {
    if curr.words.len() >= 2 {
        let total_chars: usize = curr
            .words
            .iter()
            .map(|w| w.text.chars().count().max(1))
            .sum();
        let mut passed_chars = 0usize;
        for (i, w) in curr.words.iter().enumerate() {
            let w_chars = w.text.chars().count().max(1);
            let w_end = curr
                .words
                .get(i + 1)
                .map(|n| n.time_ms)
                .unwrap_or_else(|| next_line_ms.max(w.time_ms + 800));
            if pos_ms >= w_end {
                passed_chars += w_chars;
            } else if pos_ms <= w.time_ms {
                return (passed_chars as f32 / total_chars.max(1) as f32).clamp(0.0, 1.0);
            } else {
                let span = (w_end - w.time_ms).max(1) as f32;
                let frac = (pos_ms - w.time_ms) as f32 / span;
                let exact = passed_chars as f32 + (w_chars as f32 * frac);
                return (exact / total_chars.max(1) as f32).clamp(0.0, 1.0);
            }
        }
        return 1.0;
    }

    let span = next_line_ms.saturating_sub(curr.time_ms).max(400) as f32;
    (pos_ms.saturating_sub(curr.time_ms) as f32 / span).clamp(0.0, 1.0)
}

pub fn has_non_latin_script(text: &str) -> bool {
    text.chars().any(|c| c.is_alphabetic() && c > '\u{024F}')
}

#[cfg(test)]
fn has_cjk_or_hangul(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
        )
    })
}

pub fn has_japanese_kana(text: &str) -> bool {
    text.chars().any(|c| matches!(c as u32, 0x3040..=0x30FF))
}

fn is_hanzi(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
    )
}

fn is_hangul_syllable(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7A3)
}

fn is_hangul_char(c: char) -> bool {
    matches!(
        c as u32,
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F
    )
}

fn detect_song_source_lang(lines: &[String]) -> &'static str {
    if lines.iter().any(|l| has_japanese_kana(l)) {
        return "ja";
    }
    if lines.iter().any(|l| l.chars().any(is_hangul_char)) {
        return "ko";
    }
    if lines.iter().any(|l| l.chars().any(is_hanzi)) {
        return "zh-CN";
    }
    let (mut th, mut ar, mut ru, mut hi) = (0usize, 0usize, 0usize, 0usize);
    for l in lines {
        for c in l.chars() {
            match c as u32 {
                0x0E00..=0x0E7F => th += 1,
                0x0600..=0x06FF => ar += 1,
                0x0400..=0x04FF => ru += 1,
                0x0900..=0x097F => hi += 1,
                _ => {}
            }
        }
    }
    let max = th.max(ar).max(ru).max(hi);
    if max == 0 {
        "auto"
    } else if max == th {
        "th"
    } else if max == ar {
        "ar"
    } else if max == ru {
        "ru"
    } else {
        "hi"
    }
}

fn detect_line_source_lang(line: &str, song_lang: &'static str) -> &'static str {
    if has_japanese_kana(line) {
        return "ja";
    }
    if line.chars().any(is_hangul_char) {
        return "ko";
    }
    if line.chars().any(|c| matches!(c as u32, 0x0E00..=0x0E7F)) {
        return "th";
    }
    if line.chars().any(|c| matches!(c as u32, 0x0600..=0x06FF)) {
        return "ar";
    }
    if line.chars().any(|c| matches!(c as u32, 0x0400..=0x04FF)) {
        return "ru";
    }
    if line.chars().any(is_hanzi) {
        return if song_lang == "ja" { "ja" } else { "zh-CN" };
    }
    song_lang
}

fn normalize_kana(c: char) -> char {
    let code = c as u32;
    // Map Katakana block (U+30A1..=U+30F6) down to Hiragana equivalents for uniform table lookup.
    if (0x30A1..=0x30F6).contains(&code) {
        char::from_u32(code - 0x60).unwrap_or(c)
    } else {
        c
    }
}

fn kana_pair_romaji(a: char, b: char) -> Option<&'static str> {
    Some(match (a, b) {
        ('き', 'ゃ') => "kya",
        ('き', 'ゅ') => "kyu",
        ('き', 'ょ') => "kyo",
        ('し', 'ゃ') => "sha",
        ('し', 'ゅ') => "shu",
        ('し', 'ょ') => "sho",
        ('ち', 'ゃ') => "cha",
        ('ち', 'ゅ') => "chu",
        ('ち', 'ょ') => "cho",
        ('に', 'ゃ') => "nya",
        ('に', 'ゅ') => "nyu",
        ('に', 'ょ') => "nyo",
        ('ひ', 'ゃ') => "hya",
        ('ひ', 'ゅ') => "hyu",
        ('ひ', 'ょ') => "hyo",
        ('み', 'ゃ') => "mya",
        ('み', 'ゅ') => "myu",
        ('み', 'ょ') => "myo",
        ('り', 'ゃ') => "rya",
        ('り', 'ゅ') => "ryu",
        ('り', 'ょ') => "ryo",
        ('ぎ', 'ゃ') => "gya",
        ('ぎ', 'ゅ') => "gyu",
        ('ぎ', 'ょ') => "gyo",
        ('じ', 'ゃ') => "ja",
        ('じ', 'ゅ') => "ju",
        ('じ', 'ょ') => "jo",
        ('び', 'ゃ') => "bya",
        ('び', 'ゅ') => "byu",
        ('び', 'ょ') => "byo",
        ('ぴ', 'ゃ') => "pya",
        ('ぴ', 'ゅ') => "pyu",
        ('ぴ', 'ょ') => "pyo",
        ('て', 'ぃ') => "ti",
        ('で', 'ぃ') => "di",
        ('と', 'ぅ') => "tu",
        ('ど', 'ぅ') => "du",
        ('ふ', 'ぁ') => "fa",
        ('ふ', 'ぃ') => "fi",
        ('ふ', 'ぇ') => "fe",
        ('ふ', 'ぉ') => "fo",
        ('う', 'ぃ') => "wi",
        ('う', 'ぇ') => "we",
        ('う', 'ぉ') => "wo",
        ('ゔ', 'ぁ') => "va",
        ('ゔ', 'ぃ') => "vi",
        ('ゔ', 'ぇ') => "ve",
        ('ゔ', 'ぉ') => "vo",
        ('し', 'ぇ') => "she",
        ('ち', 'ぇ') => "che",
        ('じ', 'ぇ') => "je",
        _ => return None,
    })
}

fn single_kana_romaji(c: char) -> Option<&'static str> {
    Some(match c {
        'あ' => "a",
        'い' => "i",
        'う' => "u",
        'え' => "e",
        'お' => "o",
        'ぁ' => "a",
        'ぃ' => "i",
        'ぅ' => "u",
        'ぇ' => "e",
        'ぉ' => "o",
        'か' => "ka",
        'き' => "ki",
        'く' => "ku",
        'け' => "ke",
        'こ' => "ko",
        'が' => "ga",
        'ぎ' => "gi",
        'ぐ' => "gu",
        'げ' => "ge",
        'ご' => "go",
        'さ' => "sa",
        'し' => "shi",
        'す' => "su",
        'せ' => "se",
        'そ' => "so",
        'ざ' => "za",
        'じ' => "ji",
        'ず' => "zu",
        'ぜ' => "ze",
        'ぞ' => "zo",
        'た' => "ta",
        'ち' => "chi",
        'つ' => "tsu",
        'て' => "te",
        'と' => "to",
        'だ' => "da",
        'ぢ' => "ji",
        'づ' => "zu",
        'で' => "de",
        'ど' => "do",
        'な' => "na",
        'に' => "ni",
        'ぬ' => "nu",
        'ね' => "ne",
        'の' => "no",
        'は' => "ha",
        'ひ' => "hi",
        'ふ' => "fu",
        'へ' => "he",
        'ほ' => "ho",
        'ば' => "ba",
        'び' => "bi",
        'ぶ' => "bu",
        'べ' => "be",
        'ぼ' => "bo",
        'ぱ' => "pa",
        'ぴ' => "pi",
        'ぷ' => "pu",
        'ぺ' => "pe",
        'ぽ' => "po",
        'ま' => "ma",
        'み' => "mi",
        'む' => "mu",
        'め' => "me",
        'も' => "mo",
        'や' => "ya",
        'ゆ' => "yu",
        'よ' => "yo",
        'ゃ' => "ya",
        'ゅ' => "yu",
        'ょ' => "yo",
        'ら' => "ra",
        'り' => "ri",
        'る' => "ru",
        'れ' => "re",
        'ろ' => "ro",
        'わ' => "wa",
        'ゐ' => "wi",
        'ゑ' => "we",
        'を' => "o",
        'ん' => "n",
        'ゔ' => "vu",
        'ゎ' => "wa",
        'ゕ' => "ka",
        'ゖ' => "ke",
        _ => return None,
    })
}

fn convert_japanese_romaji(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() * 2);
    let mut i = 0usize;
    let mut double_next = false;

    while i < chars.len() {
        let orig = chars[i];
        let c = normalize_kana(orig);
        if c == 'っ' {
            double_next = true;
            i += 1;
            continue;
        }
        if orig == 'ー' {
            if let Some(last) = out.chars().last()
                && matches!(last, 'a' | 'i' | 'u' | 'e' | 'o')
            {
                out.push(last);
            }
            i += 1;
            continue;
        }
        if let Some(&next) = chars.get(i + 1)
            && let Some(dig) = kana_pair_romaji(c, normalize_kana(next))
        {
            if double_next {
                if dig.starts_with("ch") {
                    out.push('t');
                } else if let Some(first) = dig.chars().next() {
                    out.push(first);
                }
                double_next = false;
            }
            out.push_str(dig);
            i += 2;
            continue;
        }
        if let Some(syl) = single_kana_romaji(c) {
            if double_next {
                if syl.starts_with("ch") {
                    out.push('t');
                } else if let Some(first) = syl.chars().next()
                    && !matches!(first, 'a' | 'i' | 'u' | 'e' | 'o' | 'n')
                {
                    out.push(first);
                }
                double_next = false;
            }
            out.push_str(syl);
            i += 1;
            continue;
        }
        double_next = false;
        if orig.is_ascii() {
            out.push(orig);
        } else {
            out.push_str(any_ascii::any_ascii_char(orig));
        }
        i += 1;
    }
    out
}

fn convert_korean_romaji(text: &str) -> String {
    const LEADS: [&str; 19] = [
        "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t",
        "p", "h",
    ];
    const MEDIALS: [&str; 21] = [
        "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo",
        "we", "wi", "yu", "eu", "ui", "i",
    ];
    const TAILS: [&str; 28] = [
        "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p",
        "p", "t", "t", "ng", "t", "t", "k", "t", "p", "",
    ];
    const LIAISON_HEADS: [&str; 28] = [
        "", "g", "kk", "ks", "n", "nj", "n", "d", "r", "lg", "lm", "lb", "ls", "lt", "lp", "r",
        "m", "b", "ps", "s", "ss", "", "j", "ch", "k", "t", "p", "",
    ];

    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() * 2);
    let mut carry_onset: Option<&'static str> = None;

    for (i, &ch) in chars.iter().enumerate() {
        if !is_hangul_syllable(ch) {
            carry_onset = None;
            if ch.is_ascii() {
                out.push(ch);
            } else {
                out.push_str(any_ascii::any_ascii_char(ch));
            }
            continue;
        }

        let code = ch as usize - 0xAC00;
        let lead = code / (21 * 28);
        let medial = (code % (21 * 28)) / 28;
        let tail = code % 28;

        let onset = if let Some(carried) = carry_onset.take() {
            carried
        } else if lead == 5
            && i > 0
            && is_hangul_syllable(chars[i - 1])
            && ((chars[i - 1] as usize - 0xAC00) % 28 == 8)
        {
            "l"
        } else {
            LEADS[lead]
        };

        out.push_str(onset);
        out.push_str(MEDIALS[medial]);

        if tail != 0 {
            let next_lead = chars
                .get(i + 1)
                .copied()
                .filter(|&n| is_hangul_syllable(n))
                .map(|n| (n as usize - 0xAC00) / (21 * 28));
            match next_lead {
                // Resyllabify final consonant before silent `ㅇ`, keeping `ㅇ` (`21`) as `"ng"`.
                Some(11) if tail != 21 => carry_onset = Some(LIAISON_HEADS[tail]),
                // Nasalization before `ㄴ`/`ㅁ` (`ㅂ->m`, `ㄱ->ng`, `ㄷ/ㅅ/ㅈ/ㅊ/ㅌ->n`).
                Some(2 | 6) => {
                    let coda = match tail {
                        1 | 2 | 3 | 9 | 24 => "ng",
                        15 | 16 => "m",
                        14 | 17 | 18 | 26 => "m",
                        7 | 19 | 20 | 22 | 23 | 25 => "n",
                        _ => TAILS[tail],
                    };
                    out.push_str(coda);
                }
                // `ㄴ` assimilates to `l` before `ㄹ`.
                Some(5) if tail == 4 => out.push('l'),
                _ => out.push_str(TAILS[tail]),
            }
        }
    }
    out
}

pub fn romanize_line(text: &str, prefer_japanese: bool) -> Option<String> {
    if !has_non_latin_script(text) {
        return None;
    }
    let has_han = text.chars().any(is_hanzi);
    if (prefer_japanese || has_japanese_kana(text)) && has_han {
        // Never emit Chinese Pinyin (`any_ascii`) for Japanese Kanji lines; `fetch_romaji_slice`
        // resolves true `sl=ja` Japanese readings online.
        return None;
    }
    let raw = if prefer_japanese || has_japanese_kana(text) {
        convert_japanese_romaji(text)
    } else if text.chars().any(is_hangul_char) {
        convert_korean_romaji(text)
    } else {
        any_ascii::any_ascii(text)
    };
    let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = normalized.trim();
    if trimmed.is_empty() || trimmed == text.trim() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub fn spawn_lyrics_worker(
    req_rx: mpsc::Receiver<LyricsRequest>,
    event_tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::Builder::new()
        .name("lyrics-worker".to_owned())
        .stack_size(256 * 1024)
        .spawn(move || {
            let agent = crate::net::http_agent();
            type RawCacheKey = (String, String, Option<u64>, LyricSource);
            type EnrichedCacheKey = (String, String, Option<u64>, LyricSource, Option<String>, bool);
            let mut raw_cache: BoundedCache<RawCacheKey, LyricsData> =
                BoundedCache::new(MAX_RAW_LYRICS_CACHE);
            let mut enriched_cache: BoundedCache<EnrichedCacheKey, LyricsData> =
                BoundedCache::new(MAX_ENRICHED_LYRICS_CACHE);

            let mut pending_req: Option<LyricsRequest> = None;
            while let Some(mut req) = pending_req.take().or_else(|| req_rx.recv().ok()) {
                while let Ok(newer) = req_rx.try_recv() {
                    req = newer;
                }

                // Include 5-second duration bucket so initial duration=0 misses cannot
                // poison subsequent exact-duration fetches once the player reports length.
                let dur_bucket = req.duration_secs.filter(|&d| d > 0).map(|d| d / 5);
                let norm_artist = req.artist.trim().to_ascii_lowercase();
                let norm_title = req.title.trim().to_ascii_lowercase();
                let track_key = (norm_artist.clone(), norm_title.clone(), dur_bucket, req.source);
                let full_key = (
                    norm_artist.clone(),
                    norm_title.clone(),
                    dur_bucket,
                    req.source,
                    req.translate_lang.clone(),
                    req.need_romaji,
                );
                // A track first played before the player reported its length is cached with
                // `None`; fall back to that entry once the duration arrives so replays stay
                // instant instead of re-running the whole enrichment.
                let no_dur_full_key = (
                    norm_artist,
                    norm_title,
                    None,
                    req.source,
                    req.translate_lang.clone(),
                    req.need_romaji,
                );
                let no_dur_track_key = (track_key.0.clone(), track_key.1.clone(), None, req.source);
                let enriched_hit = enriched_cache.get(&full_key).or_else(|| {
                    if dur_bucket.is_some() {
                        enriched_cache.get(&no_dur_full_key)
                    } else {
                        None
                    }
                });
                let raw_hit = raw_cache.get(&track_key).or_else(|| {
                    if dur_bucket.is_some() {
                        raw_cache.get(&no_dur_track_key)
                    } else {
                        None
                    }
                });

                let (base, already_enriched) = if let Some(cached) = enriched_hit {
                    (cached.clone(), true)
                } else if let Some(raw) = raw_hit {
                    (raw.clone(), false)
                } else {
                    let fetched = fetch_lyrics(
                        agent,
                        req.source,
                        &req.artist,
                        &req.title,
                        req.duration_secs,
                    );
                    if !matches!(fetched, LyricsData::NotFound) {
                        raw_cache.insert(track_key, fetched.clone());
                    }
                    (fetched, false)
                };

                let _ = event_tx.send(PlatformEvent::LyricsLoaded {
                    artist: req.artist.clone(),
                    title: req.title.clone(),
                    lyrics: base.clone(),
                });
                on_wake();

                if !already_enriched
                    && !matches!(base, LyricsData::NotFound)
                    && (req.translate_lang.is_some() || req.need_romaji)
                    && let Ok(newer) = req_rx.try_recv()
                {
                    // The UI and daemon both request on track change. Dropping identical
                    // duplicates avoids an extra raw cycle (and a skipped enrichment pass).
                    let same_request = newer.artist.trim().eq_ignore_ascii_case(req.artist.trim())
                        && newer.title.trim().eq_ignore_ascii_case(req.title.trim())
                        && newer.source == req.source
                        && newer.translate_lang == req.translate_lang
                        && newer.need_romaji == req.need_romaji;
                    if !same_request {
                        pending_req = Some(newer);
                        continue;
                    }
                }

                if !already_enriched
                    && !matches!(base, LyricsData::NotFound)
                    && (req.translate_lang.is_some() || req.need_romaji)
                {
                    let artist_name = req.artist.clone();
                    let title_name = req.title.clone();
                    let event_tx_progress = event_tx.clone();
                    let on_wake_progress = on_wake.clone();
                    let base_for_worker = base.clone();
                    let (enriched, tr_failed) = enrich_lyrics_data(
                        agent,
                        base,
                        req.translate_lang.as_deref(),
                        req.need_romaji,
                        |romajis, translations| {
                            let Some(progress) =
                                apply_partial_enrichment(&base_for_worker, romajis, translations)
                            else {
                                return;
                            };
                            let _ = event_tx_progress.send(PlatformEvent::LyricsLoaded {
                                artist: artist_name.clone(),
                                title: title_name.clone(),
                                lyrics: progress,
                            });
                            on_wake_progress();
                        },
                    );
                    if !matches!(enriched, LyricsData::NotFound) && !tr_failed {
                        enriched_cache.insert(full_key, enriched.clone());
                    }
                    let _ = event_tx.send(PlatformEvent::LyricsLoaded {
                        artist: req.artist,
                        title: req.title,
                        lyrics: enriched,
                    });
                    on_wake();
                }
                crate::platform::light::trim_heap();
            }
        })
        .expect("spawn lyrics worker thread");
}

/// Builds an enriched snapshot from the base lyrics plus whatever enrichment finished so far.
/// Progress events only carry the original text plus the new fields, so the UI can show the
/// active line translated/romanized without waiting for the whole song.
fn apply_partial_enrichment(
    base: &LyricsData,
    romajis: &[Option<String>],
    translations: &[Option<String>],
) -> Option<LyricsData> {
    match base {
        LyricsData::Synced(lines) => {
            let mut out = lines.to_vec();
            for (i, line) in out.iter_mut().enumerate() {
                if let Some(rm) = romajis.get(i).and_then(Option::as_ref) {
                    line.romaji = Some(rm.clone());
                }
                if let Some(tr) = translations.get(i).and_then(Option::as_ref) {
                    line.translation = Some(tr.clone());
                }
            }
            Some(LyricsData::Synced(Arc::from(out)))
        }
        LyricsData::Plain(lines) => {
            let mut out = lines.to_vec();
            for (i, line) in out.iter_mut().enumerate() {
                if let Some(rm) = romajis.get(i).and_then(Option::as_ref) {
                    line.romaji = Some(rm.clone());
                }
                if let Some(tr) = translations.get(i).and_then(Option::as_ref) {
                    line.translation = Some(tr.clone());
                }
            }
            Some(LyricsData::Plain(Arc::from(out)))
        }
        _ => None,
    }
}

fn enrich_lyrics_data<F>(
    agent: &Agent,
    data: LyricsData,
    translate_lang: Option<&str>,
    need_romaji: bool,
    on_progress: F,
) -> (LyricsData, bool)
where
    F: FnMut(&[Option<String>], &[Option<String>]),
{
    if translate_lang.is_none() && !need_romaji {
        return (data, false);
    }

    match data {
        LyricsData::Synced(lines_arc) => {
            let mut lines = lines_arc.to_vec();
            let texts: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
            let (romajis, translations, tr_failed) =
                enrich_lines(agent, &texts, translate_lang, need_romaji, on_progress);
            for (line, (r, t)) in lines.iter_mut().zip(romajis.into_iter().zip(translations)) {
                line.romaji = r;
                line.translation = t;
            }
            (LyricsData::Synced(Arc::from(lines)), tr_failed)
        }
        LyricsData::Plain(lines_arc) => {
            let mut lines = lines_arc.to_vec();
            let texts: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
            let (romajis, translations, tr_failed) =
                enrich_lines(agent, &texts, translate_lang, need_romaji, on_progress);
            for (line, (r, t)) in lines.iter_mut().zip(romajis.into_iter().zip(translations)) {
                line.romaji = r;
                line.translation = t;
            }
            (LyricsData::Plain(Arc::from(lines)), tr_failed)
        }
        other => (other, false),
    }
}

fn is_translatable_lyric_line(line: &str) -> bool {
    line.chars()
        .any(|c| !c.is_whitespace() && !matches!(c, '♪' | '♫' | '♬' | '-' | '.' | '•' | '…' | '~'))
}

fn normalize_single_line(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_indexed_translations(translated: &str, expected_count: usize) -> Option<Vec<String>> {
    let mut slots: Vec<Option<String>> = vec![None; expected_count];
    let mut pos = 0usize;
    let mut markers: Vec<(usize, usize, usize)> = Vec::new();
    let open = "⟪";
    let close = "⟫";
    while let Some(rel_start) = translated[pos..].find(open) {
        let abs_start = pos + rel_start;
        let inner_start = abs_start + open.len();
        let Some(rel_end) = translated[inner_start..].find(close) else {
            break;
        };
        let inner = translated[inner_start..inner_start + rel_end].trim();
        let after_marker = inner_start + rel_end + close.len();
        if let Ok(idx) = inner.parse::<usize>()
            && idx < expected_count
        {
            markers.push((idx, abs_start, after_marker));
        }
        pos = after_marker.min(translated.len());
    }
    if markers.len() != expected_count {
        return None;
    }
    let mut seen = 0usize;
    for (m_pos, &(idx, _, content_start)) in markers.iter().enumerate() {
        let content_end = markers
            .get(m_pos + 1)
            .map_or(translated.len(), |&(_, next_start, _)| next_start);
        if content_end < content_start || slots[idx].is_some() {
            return None;
        }
        slots[idx] = Some(normalize_single_line(
            &translated[content_start..content_end],
        ));
        seen += 1;
    }
    if seen != expected_count {
        return None;
    }
    slots.into_iter().collect()
}

fn translate_indexed_slice(
    agent: &Agent,
    items: &[(usize, &str)],
    source_lang: &str,
    target_lang: &str,
    out: &mut [Option<String>],
) -> bool {
    if items.is_empty() {
        return false;
    }
    if items.len() == 1 {
        let (orig_idx, line) = items[0];
        let mut resp = query_google_translate(agent, line, source_lang, target_lang, false);
        if resp.is_none() {
            std::thread::sleep(Duration::from_millis(120));
            resp = query_google_translate(agent, line, source_lang, target_lang, false);
        }
        if let Some((Some(tr), _)) = resp {
            let cleaned = normalize_single_line(&tr);
            if !cleaned.is_empty() && !cleaned.eq_ignore_ascii_case(line.trim()) {
                out[orig_idx] = Some(cleaned);
            }
            return false;
        }
        return true;
    }

    let query: String = items
        .iter()
        .enumerate()
        .map(|(k, (_, text))| format!("⟪{k}⟫ {}", text.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    if let Some((Some(tr_block), _)) =
        query_google_translate(agent, &query, source_lang, target_lang, false)
        && let Some(parsed) = parse_indexed_translations(&tr_block, items.len())
    {
        for ((orig_idx, orig_line), tr_line) in items.iter().zip(parsed) {
            if !tr_line.is_empty() && !tr_line.eq_ignore_ascii_case(orig_line.trim()) {
                out[*orig_idx] = Some(tr_line);
            }
        }
        return false;
    }

    // Batch failed or Google split/dropped a marker: bisect cleanly down to single-line queries.
    let mid = items.len() / 2;
    let left_err = translate_indexed_slice(agent, &items[..mid], source_lang, target_lang, out);
    let right_err = translate_indexed_slice(agent, &items[mid..], source_lang, target_lang, out);
    left_err || right_err
}

fn fetch_romaji_slice(
    agent: &Agent,
    items: &[(usize, &str)],
    source_lang: &str,
    target_lang: &str,
    out: &mut [Option<String>],
) {
    if items.is_empty() {
        return;
    }
    if items.len() == 1 {
        let (orig_idx, orig_line) = items[0];
        if let Some((_, Some(rm))) =
            query_google_translate(agent, orig_line, source_lang, target_lang, true)
        {
            let cleaned = normalize_single_line(&rm);
            if !cleaned.is_empty() && !cleaned.eq_ignore_ascii_case(orig_line.trim()) {
                out[orig_idx] = Some(cleaned);
            }
        }
        return;
    }
    let query: String = items
        .iter()
        .enumerate()
        .map(|(k, (_, line))| format!("⟪{k}⟫ {}", normalize_single_line(line)))
        .collect::<Vec<_>>()
        .join("\n");
    if let Some((_, Some(rm_block))) =
        query_google_translate(agent, &query, source_lang, target_lang, true)
        && let Some(parsed) = parse_indexed_translations(&rm_block, items.len())
    {
        for ((orig_idx, orig_line), rm_line) in items.iter().zip(parsed) {
            if !rm_line.is_empty()
                && !rm_line.eq_ignore_ascii_case(orig_line.trim())
                && !rm_line.contains('⟪')
            {
                out[*orig_idx] = Some(rm_line);
            }
        }
        return;
    }
    let mid = items.len() / 2;
    fetch_romaji_slice(agent, &items[..mid], source_lang, target_lang, out);
    fetch_romaji_slice(agent, &items[mid..], source_lang, target_lang, out);
}

/// Lines per Google Translate batch. Larger batches mean fewer round trips, and a failed
/// batch still bisects down to single lines, so the worst case is unchanged.
const ENRICH_BATCH_LINES: usize = 12;
/// Google batches fetched concurrently. Keeps first-line latency near one round trip while
/// staying well below rate-limit territory.
const ENRICH_CONCURRENCY: usize = 4;

/// A single Google Translate unit of work: a batch of lyric lines plus the directions needed.
struct EnrichJob<'a> {
    items: Vec<(usize, &'a str)>,
    source_lang: &'static str,
    target_lang: String,
    translate: bool,
    romaji: bool,
}

impl EnrichJob<'_> {
    fn first_line(&self) -> usize {
        self.items.first().map_or(usize::MAX, |(idx, _)| *idx)
    }
}

#[derive(Default)]
struct EnrichOutcome {
    translations: Vec<(usize, Option<String>)>,
    romajis: Vec<(usize, Option<String>)>,
    tr_failed: bool,
    changed: bool,
}

fn build_indexed_query(items: &[(usize, &str)]) -> String {
    items
        .iter()
        .enumerate()
        .map(|(k, (_, text))| format!("⟪{k}⟫ {}", normalize_single_line(text)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn apply_translation_results(
    items: &[(usize, &str)],
    parsed: &[String],
    out: &mut [Option<String>],
) {
    for ((orig_idx, orig_line), tr_line) in items.iter().zip(parsed) {
        if !tr_line.is_empty() && !tr_line.eq_ignore_ascii_case(orig_line.trim()) {
            out[*orig_idx] = Some(tr_line.clone());
        }
    }
}

fn apply_romaji_results(items: &[(usize, &str)], parsed: &[String], out: &mut [Option<String>]) {
    for ((orig_idx, orig_line), rm_line) in items.iter().zip(parsed) {
        if !rm_line.is_empty()
            && !rm_line.eq_ignore_ascii_case(orig_line.trim())
            && !rm_line.contains('⟪')
        {
            out[*orig_idx] = Some(rm_line.clone());
        }
    }
}

/// Runs one batch. Translation and romaji are requested in a single `dt=t`+`dt=rm` call when
/// both are needed for the same source language, which halves Google round trips. If the
/// combined response cannot be parsed, it falls back to the separate indexed passes.
fn run_enrich_job(agent: &Agent, job: &EnrichJob<'_>, lines_len: usize) -> EnrichOutcome {
    let mut tr_out = vec![None; lines_len];
    let mut rm_out = vec![None; lines_len];
    let mut tr_failed = false;
    let target = job.target_lang.as_str();

    if job.translate && job.romaji {
        let query = build_indexed_query(&job.items);
        match query_google_translate(agent, &query, job.source_lang, target, true) {
            Some((tr_block, rm_block)) => {
                match tr_block
                    .as_deref()
                    .and_then(|block| parse_indexed_translations(block, job.items.len()))
                {
                    Some(parsed) => {
                        apply_translation_results(&job.items, &parsed, &mut tr_out);
                    }
                    None => {
                        tr_failed = translate_indexed_slice(
                            agent,
                            &job.items,
                            job.source_lang,
                            target,
                            &mut tr_out,
                        );
                    }
                }
                let romaji_ok = rm_block
                    .as_deref()
                    .and_then(|block| parse_indexed_translations(block, job.items.len()))
                    .map(|parsed| apply_romaji_results(&job.items, &parsed, &mut rm_out))
                    .is_some();
                if !romaji_ok {
                    fetch_romaji_slice(agent, &job.items, job.source_lang, target, &mut rm_out);
                }
            }
            None => {
                tr_failed = translate_indexed_slice(
                    agent,
                    &job.items,
                    job.source_lang,
                    target,
                    &mut tr_out,
                );
                fetch_romaji_slice(agent, &job.items, job.source_lang, target, &mut rm_out);
            }
        }
    } else if job.translate {
        tr_failed =
            translate_indexed_slice(agent, &job.items, job.source_lang, target, &mut tr_out);
    } else if job.romaji {
        fetch_romaji_slice(agent, &job.items, job.source_lang, target, &mut rm_out);
    }

    let translations: Vec<(usize, Option<String>)> = job
        .items
        .iter()
        .map(|(idx, _)| (*idx, tr_out[*idx].take()))
        .collect();
    let romajis: Vec<(usize, Option<String>)> = job
        .items
        .iter()
        .map(|(idx, _)| (*idx, rm_out[*idx].take()))
        .collect();
    let changed =
        translations.iter().any(|(_, v)| v.is_some()) || romajis.iter().any(|(_, v)| v.is_some());
    EnrichOutcome {
        translations,
        romajis,
        tr_failed,
        changed,
    }
}

/// Enriches lyric lines and reports partial results as each batch lands, so the first
/// visible translated/romanized line appears after roughly one network round trip instead
/// of after the whole song has been processed.
fn enrich_lines<F>(
    agent: &Agent,
    lines: &[String],
    translate_lang: Option<&str>,
    need_romaji: bool,
    mut on_progress: F,
) -> (Vec<Option<String>>, Vec<Option<String>>, bool)
where
    F: FnMut(&[Option<String>], &[Option<String>]),
{
    let mut romajis = vec![None; lines.len()];
    let mut translations = vec![None; lines.len()];
    if lines.is_empty() {
        return (romajis, translations, false);
    }

    let song_lang = detect_song_source_lang(lines);
    let is_japanese_song = song_lang == "ja";
    let tl = translate_lang.map(str::trim).filter(|s| !s.is_empty());

    // Local romanization needs no network. Running it first means Hangul and kana lines are
    // ready for the very first progress event instead of waiting behind translation.
    if need_romaji {
        // Korean lines are romanized accurately locally with Revised Romanization rules
        // (`사랑해요` -> `saranghaeyo`, `감사합니다` -> `gamsahamnida`).
        for (i, orig) in lines.iter().enumerate() {
            if orig.chars().any(is_hangul_char) && !has_japanese_kana(orig) {
                romajis[i] = romanize_line(orig, false);
            }
        }
    }

    // Plan translation batches first so identical romaji batches can merge into them.
    let mut jobs: Vec<EnrichJob<'_>> = Vec::new();
    if let Some(target) = tl {
        let translatable: Vec<(usize, &str)> = lines
            .iter()
            .enumerate()
            .filter_map(|(idx, l)| {
                let trimmed = l.trim();
                is_translatable_lyric_line(trimmed).then_some((idx, trimmed))
            })
            .collect();
        for batch in translatable.chunks(ENRICH_BATCH_LINES) {
            jobs.push(EnrichJob {
                items: batch.to_vec(),
                source_lang: song_lang,
                target_lang: target.to_owned(),
                translate: true,
                romaji: false,
            });
        }
    }

    if need_romaji {
        let rm_tl = tl.unwrap_or("en");
        let mut by_lang: std::collections::BTreeMap<&'static str, Vec<(usize, &str)>> =
            std::collections::BTreeMap::new();
        for (idx, l) in lines.iter().enumerate() {
            let trimmed = l.trim();
            if romajis[idx].is_none()
                && has_non_latin_script(trimmed)
                && is_translatable_lyric_line(trimmed)
            {
                let sl = detect_line_source_lang(trimmed, song_lang);
                by_lang.entry(sl).or_default().push((idx, trimmed));
            }
        }
        for (sl, items) in by_lang {
            for batch in items.chunks(ENRICH_BATCH_LINES) {
                let batch_items = batch.to_vec();
                // Same source language and same lines as a translation batch: ask Google for
                // translation and transliteration together.
                let merge = jobs.iter_mut().find(|job| {
                    job.translate
                        && !job.romaji
                        && job.source_lang == sl
                        && job.items.len() == batch_items.len()
                        && job
                            .items
                            .iter()
                            .zip(batch_items.iter())
                            .all(|(a, b)| a.0 == b.0)
                });
                if let Some(job) = merge {
                    job.romaji = true;
                } else {
                    jobs.push(EnrichJob {
                        items: batch_items,
                        source_lang: sl,
                        target_lang: rm_tl.to_owned(),
                        translate: false,
                        romaji: true,
                    });
                }
            }
        }
    }

    // Emit the earliest lyric lines first: playback usually starts near the top of the song.
    jobs.sort_by_key(EnrichJob::first_line);

    let mut tr_failed = false;
    let lines_len = lines.len();
    for wave in jobs.chunks(ENRICH_CONCURRENCY) {
        let (tx, rx) = mpsc::channel::<EnrichOutcome>();
        std::thread::scope(|scope| {
            let mut spawned = 0usize;
            for job in wave {
                let tx = tx.clone();
                let spawned_ok = std::thread::Builder::new()
                    .name("lyric-enrich".to_owned())
                    .stack_size(192 * 1024)
                    .spawn_scoped(scope, move || {
                        let outcome =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                run_enrich_job(agent, job, lines_len)
                            }))
                            .unwrap_or_default();
                        let _ = tx.send(outcome);
                    })
                    .is_ok();
                if spawned_ok {
                    spawned += 1;
                }
            }
            drop(tx);
            for _ in 0..spawned {
                let Ok(outcome) = rx.recv() else {
                    break;
                };
                tr_failed |= outcome.tr_failed;
                for (idx, value) in outcome.translations {
                    if value.is_some() {
                        translations[idx] = value;
                    }
                }
                for (idx, value) in outcome.romajis {
                    if value.is_some() {
                        romajis[idx] = value;
                    }
                }
                if outcome.changed {
                    on_progress(&romajis, &translations);
                }
            }
        });
    }

    if need_romaji {
        // Offline fallback for kana-only Japanese lines or remaining non-Kanji non-Latin lines.
        let mut filled_local = false;
        for (i, orig) in lines.iter().enumerate() {
            if romajis[i].is_none()
                && let Some(rm) = romanize_line(orig, is_japanese_song)
            {
                romajis[i] = Some(rm);
                filled_local = true;
            }
        }
        if filled_local {
            on_progress(&romajis, &translations);
        }
    }

    (romajis, translations, tr_failed)
}

const TRANSLATE_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn query_google_translate_endpoint(
    agent: &Agent,
    endpoint: &str,
    client: &str,
    text: &str,
    source_lang: &str,
    target_lang: &str,
    want_romaji: bool,
) -> Option<(Option<String>, Option<String>)> {
    let mut req = agent
        .get(endpoint)
        .header("User-Agent", TRANSLATE_USER_AGENT)
        .query("client", client)
        .query("sl", source_lang)
        .query("tl", target_lang)
        .query("dt", "t");
    if want_romaji {
        req = req.query("dt", "rm");
    }
    let body = req
        .query("q", text)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    let (tr, rm) = parse_google_translate_json(&body);
    if tr.is_none() && rm.is_none() {
        return None;
    }
    Some((tr, rm))
}

fn query_google_translate(
    agent: &Agent,
    text: &str,
    source_lang: &str,
    target_lang: &str,
    want_romaji: bool,
) -> Option<(Option<String>, Option<String>)> {
    query_google_translate_endpoint(
        agent,
        "https://translate.googleapis.com/translate_a/single",
        "gtx",
        text,
        source_lang,
        target_lang,
        want_romaji,
    )
    .or_else(|| {
        query_google_translate_endpoint(
            agent,
            "https://clients5.google.com/translate_a/single",
            "dict-chrome-ex",
            text,
            source_lang,
            target_lang,
            want_romaji,
        )
    })
}

fn push_romaji(out: &mut String, romaji: &str) {
    if !out.is_empty() && !out.ends_with('\n') && !romaji.starts_with('\n') {
        out.push(' ');
    }
    out.push_str(romaji);
}

fn collect_translation(block: &serde_json::Value, out: &mut String) {
    let Some(arr) = block.as_array() else {
        return;
    };
    if arr.first().is_some_and(|v| v.as_str().is_some()) {
        // A single segment: [translation, source, ...].
        if let Some(text) = arr.first().and_then(|v| v.as_str()) {
            out.push_str(text);
        }
    } else {
        // A list of sentence segments.
        for seg in arr {
            if let Some(text) = seg
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
            {
                out.push_str(text);
            }
        }
    }
}

pub fn parse_google_translate_json(body: &str) -> (Option<String>, Option<String>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return (None, None);
    };
    let Some(blocks) = val.get(0).and_then(|v| v.as_array()) else {
        return (None, None);
    };

    let mut translated = String::new();
    let mut romaji = String::new();

    // Requesting `dt=t` and `dt=rm` together nests two blocks: the translation segments
    // followed by a dedicated transliteration block shaped `[null, null, null, "romaji"]`.
    let combined = blocks.len() > 1
        && blocks[1]
            .as_array()
            .is_some_and(|block| block.first().is_some_and(|v| v.is_null()));

    if combined {
        if let Some(block) = blocks.first() {
            collect_translation(block, &mut translated);
        }
        for block in blocks.iter().skip(1) {
            if let Some(arr) = block.as_array()
                && arr.first().is_some_and(|v| v.is_null())
                && let Some(rm) = arr.get(3).and_then(|v| v.as_str())
            {
                push_romaji(&mut romaji, rm);
            }
        }
    } else {
        for item in blocks {
            let Some(arr) = item.as_array() else {
                continue;
            };
            if let Some(t) = arr.first().and_then(|v| v.as_str()) {
                translated.push_str(t);
            }
            // In a `dt=rm`-only response, source transliteration sits at index 3.
            // (Index 2 is the target transliteration for some language pairs.)
            if let Some(rm) = arr.get(3).and_then(|v| v.as_str()) {
                push_romaji(&mut romaji, rm);
            }
        }
    }

    let tr_out = (!translated.trim().is_empty()).then_some(translated);
    let rm_out = (!romaji.trim().is_empty()).then_some(romaji);
    (tr_out, rm_out)
}

fn fetch_lyrics(
    agent: &Agent,
    source: LyricSource,
    artist: &str,
    title: &str,
    duration_secs: Option<u64>,
) -> LyricsData {
    let candidates = build_search_candidates(artist, title);
    // Automatic cross-source fallback: tries the preferred provider first and falls through
    // every remaining source if fetching fails or returns no matching lyrics (Windows & Linux).
    for provider in source.fallback_chain() {
        if let Some(data) = fetch_from_provider(agent, provider, &candidates, duration_secs) {
            return data;
        }
    }
    LyricsData::NotFound
}

fn fetch_from_provider(
    agent: &Agent,
    provider: LyricSource,
    candidates: &[(String, String)],
    duration_secs: Option<u64>,
) -> Option<LyricsData> {
    match provider {
        LyricSource::BetterLyrics => {
            for (cand_artist, cand_title) in candidates {
                if let Some(data) = query_better_lyrics(agent, cand_artist, cand_title) {
                    return Some(data);
                }
            }
            None
        }
        LyricSource::Unison => {
            for (cand_artist, cand_title) in candidates {
                if let Some(data) = query_unison(agent, cand_artist, cand_title) {
                    return Some(data);
                }
            }
            None
        }
        LyricSource::BiniLyrics => {
            for (cand_artist, cand_title) in candidates {
                if let Some(data) = query_binilyrics(agent, cand_artist, cand_title, duration_secs)
                {
                    return Some(data);
                }
            }
            None
        }
        LyricSource::QQMusic => {
            for (cand_artist, cand_title) in candidates {
                if let Some(data) = query_qqmusic(agent, cand_artist, cand_title, duration_secs) {
                    return Some(data);
                }
            }
            None
        }
        LyricSource::LrcLib | LyricSource::Auto => {
            for (cand_artist, cand_title) in candidates {
                if let Some(data) = query_lrclib_get(agent, cand_artist, cand_title, duration_secs)
                {
                    return Some(data);
                }
            }
            for (cand_artist, cand_title) in candidates {
                if let Some(data) =
                    query_lrclib_search(agent, cand_artist, cand_title, duration_secs)
                {
                    return Some(data);
                }
            }
            None
        }
    }
}

#[derive(Deserialize)]
struct BetterLyricsResp {
    ttml: Option<String>,
}

fn query_better_lyrics(agent: &Agent, artist: &str, title: &str) -> Option<LyricsData> {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return None;
    }
    let body = agent
        .get("https://api.betterlyrics.org/getLyrics")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .query("a", artist)
        .query("s", title)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    let parsed: BetterLyricsResp = serde_json::from_str(&body).ok()?;
    let ttml = parsed.ttml?;
    parse_ttml_or_lrc(&ttml)
}

#[derive(Deserialize)]
struct UnisonEnvelope {
    success: Option<bool>,
    data: Option<UnisonData>,
}

#[derive(Deserialize)]
struct UnisonData {
    lyrics: Option<String>,
}

fn query_unison(agent: &Agent, artist: &str, title: &str) -> Option<LyricsData> {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return None;
    }
    let body = agent
        .get("https://unison.betterlyrics.org/lyrics")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .query("song", title)
        .query("artist", artist)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    let parsed: UnisonEnvelope = serde_json::from_str(&body).ok()?;
    if parsed.success != Some(true) {
        return None;
    }
    let raw = parsed.data?.lyrics?;
    parse_ttml_or_lrc(&raw)
}

#[derive(Deserialize)]
struct BiniSearchResp {
    results: Option<Vec<BiniResult>>,
}

#[derive(Deserialize)]
struct BiniResult {
    artist_name: Option<String>,
    track_name: Option<String>,
    duration: Option<f64>,
    #[serde(rename = "lyricsUrl")]
    lyrics_url: Option<String>,
}

fn query_binilyrics(
    agent: &Agent,
    artist: &str,
    title: &str,
    duration_secs: Option<u64>,
) -> Option<LyricsData> {
    if title.trim().is_empty() {
        return None;
    }
    // BiniLyrics transitioned to lrc.red/api/v1 (lyrics-api.binimum.org redirects here).
    let search_body = agent
        .get("https://lrc.red/api/v1")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .query("artist", artist)
        .query("title", title)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_string()
        .ok()?;
    let parsed: BiniSearchResp = serde_json::from_str(&search_body).ok()?;
    let artist_lower = artist.trim().to_ascii_lowercase();
    let best = parsed
        .results?
        .into_iter()
        .filter(|r| {
            let t_ok = r
                .track_name
                .as_deref()
                .is_some_and(|t| titles_match(t, title));
            let a_ok = artist_lower.is_empty()
                || r.artist_name
                    .as_deref()
                    .is_some_and(|a| artist_matches_loosely(a, &artist_lower));
            let d_ok = match (duration_secs.filter(|&d| d > 10), r.duration.filter(|&d| d > 10.0))
            {
                (Some(exp), Some(got)) => (got - exp as f64).abs() <= 25.0,
                _ => true,
            };
            t_ok && a_ok && d_ok
        })
        .min_by_key(|r| match (duration_secs, r.duration) {
            (Some(exp), Some(got)) => (got - exp as f64).abs().round() as u64,
            _ => 30,
        })?;
    let lyrics_url = best.lyrics_url?;
    if !lyrics_url.starts_with("https://") {
        return None;
    }
    let raw = agent
        .get(&lyrics_url)
        .header("User-Agent", LRCLIB_USER_AGENT)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    parse_ttml_or_lrc(&raw)
}

#[derive(Deserialize)]
struct QqSearchResp {
    data: Option<QqSearchData>,
}

#[derive(Deserialize)]
struct QqSearchData {
    song: Option<QqSongBlock>,
}

#[derive(Deserialize)]
struct QqSongBlock {
    list: Option<Vec<QqSongItem>>,
}

#[derive(Deserialize)]
struct QqSongItem {
    songmid: Option<String>,
    songname: Option<String>,
    interval: Option<u64>,
    singer: Option<Vec<QqSinger>>,
}

#[derive(Deserialize)]
struct QqSinger {
    name: Option<String>,
}

#[derive(Deserialize)]
struct QqLyricResp {
    lyric: Option<String>,
}

fn query_qqmusic(
    agent: &Agent,
    artist: &str,
    title: &str,
    duration_secs: Option<u64>,
) -> Option<LyricsData> {
    if title.trim().is_empty() {
        return None;
    }
    let q = if artist.trim().is_empty() {
        title.trim().to_owned()
    } else {
        format!("{} {}", artist.trim(), title.trim())
    };
    let search_body = agent
        .get("https://c.y.qq.com/soso/fcgi-bin/client_search_cp")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .header("Referer", "https://y.qq.com/")
        .query("w", &q)
        .query("format", "json")
        .query("n", "5")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_string()
        .ok()?;
    let parsed: QqSearchResp = serde_json::from_str(&search_body).ok()?;
    let artist_lower = artist.trim().to_ascii_lowercase();
    let best = parsed
        .data?
        .song?
        .list?
        .into_iter()
        .filter(|item| {
            let t_ok = item
                .songname
                .as_deref()
                .is_some_and(|t| titles_match(t, title));
            let a_ok = artist_lower.is_empty()
                || item.singer.as_deref().is_some_and(|singers| {
                    singers.iter().any(|s| {
                        s.name
                            .as_deref()
                            .is_some_and(|n| artist_matches_loosely(n, &artist_lower))
                    })
                });
            let d_ok = match (duration_secs.filter(|&d| d > 10), item.interval.filter(|&d| d > 10)) {
                (Some(exp), Some(got)) => exp.abs_diff(got) <= 25,
                _ => true,
            };
            t_ok && a_ok && d_ok
        })
        .min_by_key(|item| match (duration_secs, item.interval) {
            (Some(exp), Some(got)) => exp.abs_diff(got),
            _ => 30,
        })?;
    let songmid = best.songmid?;
    let lyric_body = agent
        .get("https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .header("Referer", "https://y.qq.com/portal/player.html")
        .query("songmid", &songmid)
        .query("format", "json")
        .query("g_tk", "5381")
        .query("inCharset", "utf8")
        .query("outCharset", "utf-8")
        .query("platform", "yqq.json")
        .query("needNewCode", "0")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    let lyric_resp: QqLyricResp = serde_json::from_str(&lyric_body).ok()?;
    let lrc_raw = decode_base64_str(lyric_resp.lyric?.trim())?;
    let lines = parse_lrc(&lrc_raw);
    if lines.is_empty() {
        None
    } else {
        Some(LyricsData::Synced(Arc::from(lines)))
    }
}

fn parse_ttml_or_lrc(raw: &str) -> Option<LyricsData> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("<p") && (trimmed.contains("<tt") || trimmed.contains("begin=")) {
        let lines = parse_ttml(trimmed);
        if !lines.is_empty() {
            return Some(LyricsData::Synced(Arc::from(lines)));
        }
    }
    let lrc = parse_lrc(trimmed);
    if !lrc.is_empty() {
        return Some(LyricsData::Synced(Arc::from(lrc)));
    }
    None
}

fn extract_xml_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(pos) = rest.find(attr) {
        let before_ok = pos == 0
            || rest.as_bytes()[pos - 1].is_ascii_whitespace()
            || rest.as_bytes()[pos - 1] == b'<';
        let after = &rest[pos + attr.len()..];
        if before_ok
            && let Some(eq_rest) = after.trim_start().strip_prefix('=')
        {
            let val_rest = eq_rest.trim_start();
            let quote = val_rest.chars().next()?;
            if quote == '"' || quote == '\'' {
                let inner = &val_rest[1..];
                let end = inner.find(quote)?;
                return Some(&inner[..end]);
            }
        }
        rest = after;
    }
    None
}

fn parse_ttml_timestamp(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_end_matches('s');
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    let (hours, mins, sec_str): (u64, u64, &str) = match parts.as_slice() {
        [sec] => (0, 0, sec),
        [m, sec] => (0, m.trim().parse().ok()?, sec),
        [h, m, sec] => (h.trim().parse().ok()?, m.trim().parse().ok()?, sec),
        _ => return None,
    };
    let (whole_s, frac_s) = match sec_str.split_once('.') {
        Some((w, f)) => (w, f),
        None => (sec_str, "0"),
    };
    let secs: u64 = whole_s.trim().parse().ok()?;
    let digits = frac_s.trim();
    let ms: u64 = match digits.len() {
        0 => 0,
        1 => digits.parse::<u64>().ok()? * 100,
        2 => digits.parse::<u64>().ok()? * 10,
        _ => digits[..3].parse::<u64>().ok()?,
    };
    Some((hours * 3600 + mins * 60 + secs) * 1000 + ms)
}

fn xml_unescape(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                if let Ok(code) = u32::from_str_radix(&entity[2..], 16)
                    && let Some(ch) = char::from_u32(code)
                {
                    out.push(ch);
                }
            }
            _ if entity.starts_with('#') => {
                if let Ok(code) = entity[1..].parse::<u32>()
                    && let Some(ch) = char::from_u32(code)
                {
                    out.push(ch);
                }
            }
            _ => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// Parses Apple Music / Better Lyrics / Unison / BiniLyrics TTML into synced lines
/// with word-level `LyricWord` timings when `<span begin="...">` tags are present.
pub fn parse_ttml(xml: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(p_idx) = cursor.find("<p") {
        let after_p = &cursor[p_idx + 2..];
        let next_ch = after_p.chars().next();
        if !matches!(next_ch, Some(c) if c.is_ascii_whitespace() || c == '>') {
            cursor = after_p;
            continue;
        }
        let Some(open_end) = after_p.find('>') else {
            break;
        };
        let open_tag = &after_p[..open_end];
        let content_start = &after_p[open_end + 1..];
        let Some(close_idx) = content_start.find("</p>") else {
            break;
        };
        let body = &content_start[..close_idx];
        cursor = &content_start[close_idx + 4..];

        let Some(begin_ms) = extract_xml_attr(open_tag, "begin").and_then(parse_ttml_timestamp)
        else {
            continue;
        };
        let end_ms = extract_xml_attr(open_tag, "end").and_then(parse_ttml_timestamp);

        let mut text = String::with_capacity(body.len().min(128));
        let mut words: Vec<LyricWord> = Vec::new();
        let mut inner = body;
        while let Some(lt) = inner.find('<') {
            let plain = &inner[..lt];
            if !plain.is_empty() {
                text.push_str(&xml_unescape(plain));
            }
            let tag_rest = &inner[lt + 1..];
            let Some(gt) = tag_rest.find('>') else {
                break;
            };
            let tag = &tag_rest[..gt];
            inner = &tag_rest[gt + 1..];
            if tag.starts_with("span")
                && tag
                    .as_bytes()
                    .get(4)
                    .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
            {
                let span_begin = extract_xml_attr(tag, "begin").and_then(parse_ttml_timestamp);
                if let Some(span_close) = inner.find("</span>") {
                    let span_raw = &inner[..span_close];
                    inner = &inner[span_close + 7..];
                    // Strip nested inline tags if any (e.g. background cues).
                    let mut span_txt = String::new();
                    let mut s_rest = span_raw;
                    while let Some(slt) = s_rest.find('<') {
                        span_txt.push_str(&s_rest[..slt]);
                        if let Some(sgt) = s_rest[slt..].find('>') {
                            s_rest = &s_rest[slt + sgt + 1..];
                        } else {
                            s_rest = "";
                            break;
                        }
                    }
                    span_txt.push_str(s_rest);
                    let decoded = xml_unescape(&span_txt);
                    if !decoded.trim().is_empty() {
                        text.push_str(&decoded);
                        if let Some(w_ms) = span_begin {
                            words.push(LyricWord {
                                time_ms: w_ms,
                                text: decoded,
                            });
                        }
                    }
                }
            }
        }
        if !inner.is_empty() {
            text.push_str(&xml_unescape(inner));
        }

        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.is_empty() {
            continue;
        }
        let mut normalized = normalized;
        normalized.shrink_to_fit();
        words.shrink_to_fit();
        out.push(LyricLine {
            time_ms: begin_ms,
            end_ms,
            text: normalized,
            words,
            romaji: None,
            translation: None,
        });
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

fn decode_base64_str(input: &str) -> Option<String> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if let Some(&c_byte) = chunk.get(2)
            && c_byte != b'='
        {
            let c = val(c_byte)?;
            out.push((b << 4) | (c >> 2));
            if let Some(&d_byte) = chunk.get(3)
                && d_byte != b'='
            {
                let d = val(d_byte)?;
                out.push((c << 6) | d);
            }
        }
    }
    String::from_utf8(out).ok()
}

const LRCLIB_USER_AGENT: &str =
    "LiebertDynamicIsland/0.6.5 (https://github.com/Zahwan316/liebert-dynamic-island)";

fn query_lrclib_get(
    agent: &Agent,
    artist: &str,
    title: &str,
    duration_secs: Option<u64>,
) -> Option<LyricsData> {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return None;
    }
    if let Some(dur) = duration_secs.filter(|&d| d > 0)
        && let Some(data) = call_lrclib_get(agent, artist, title, Some(dur), duration_secs)
    {
        return Some(data);
    }
    call_lrclib_get(agent, artist, title, None, duration_secs)
}

fn call_lrclib_get(
    agent: &Agent,
    artist: &str,
    title: &str,
    duration_query: Option<u64>,
    expected_duration: Option<u64>,
) -> Option<LyricsData> {
    let mut req = agent
        .get("https://lrclib.net/api/get")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .query("artist_name", artist)
        .query("track_name", title);
    if let Some(dur) = duration_query {
        req = req.query("duration", dur.to_string());
    }
    let body = req
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    let parsed: LrcLibResponse = serde_json::from_str(&body).ok()?;
    if !duration_is_compatible(&parsed, expected_duration, 25.0) {
        return None;
    }
    response_to_lyrics(parsed)
}

fn duration_is_compatible(
    resp: &LrcLibResponse,
    expected: Option<u64>,
    max_delta_secs: f64,
) -> bool {
    let Some(exp) = expected.filter(|&d| d > 10) else {
        return true;
    };
    let Some(got) = resp.duration.filter(|&d| d > 10.0) else {
        return true;
    };
    (got - exp as f64).abs() <= max_delta_secs
}

fn normalize_match_tokens(s: &str) -> Vec<String> {
    strip_title_noise(s)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn titles_match(returned: &str, expected: &str) -> bool {
    let r_norm = strip_title_noise(returned).to_lowercase();
    let e_norm = strip_title_noise(expected).to_lowercase();
    if r_norm.is_empty() || e_norm.is_empty() {
        return false;
    }
    if r_norm == e_norm {
        return true;
    }
    let r_toks = normalize_match_tokens(returned);
    let e_toks = normalize_match_tokens(expected);
    if r_toks.is_empty() || e_toks.is_empty() {
        return false;
    }
    let matches = e_toks.iter().filter(|tok| r_toks.contains(*tok)).count();
    if e_toks.len() == 1 {
        return matches == 1 && (r_toks.len() <= 3 || r_norm.contains(&e_norm));
    }
    let min_needed = (e_toks.len() * 2).div_ceil(3);
    matches >= min_needed
}

fn lrc_candidate_matches(
    item: &LrcLibResponse,
    expected_artist: &str,
    expected_title: &str,
    duration_secs: Option<u64>,
) -> bool {
    if !duration_is_compatible(item, duration_secs, 25.0) {
        return false;
    }
    let Some(track_name) = item.track_name.as_deref() else {
        return false;
    };
    if !titles_match(track_name, expected_title) {
        return false;
    }
    let clean_exp_artist = clean_artist_name(expected_artist).to_lowercase();
    if !clean_exp_artist.is_empty() {
        let Some(ret_artist) = item.artist_name.as_deref() else {
            return false;
        };
        if !artist_matches_loosely(ret_artist, &clean_exp_artist) {
            return false;
        }
    }
    true
}

fn rank_search_results(
    list: &mut [LrcLibResponse],
    artist_hint: &str,
    title_hint: &str,
    duration_secs: Option<u64>,
) {
    let target = duration_secs.filter(|&d| d > 0).map(|d| d as f64);
    let artist_l = clean_artist_name(artist_hint).to_ascii_lowercase();
    let title_l = strip_title_noise(title_hint).to_ascii_lowercase();
    list.sort_by(|a, b| {
        let a_synced = a
            .synced_lyrics
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());
        let b_synced = b
            .synced_lyrics
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());

        let a_dur_ok = target.is_none_or(|t| a.duration.is_none_or(|d| (d - t).abs() <= 20.0));
        let b_dur_ok = target.is_none_or(|t| b.duration.is_none_or(|d| (d - t).abs() <= 20.0));

        let a_artist_ok = artist_l.is_empty()
            || a.artist_name
                .as_ref()
                .is_some_and(|s| artist_matches_loosely(s, &artist_l));
        let b_artist_ok = artist_l.is_empty()
            || b.artist_name
                .as_ref()
                .is_some_and(|s| artist_matches_loosely(s, &artist_l));

        let a_title_ok = !title_l.is_empty()
            && a.track_name
                .as_deref()
                .is_some_and(|s| titles_match(s, &title_l));
        let b_title_ok = !title_l.is_empty()
            && b.track_name
                .as_deref()
                .is_some_and(|s| titles_match(s, &title_l));

        let a_diff = target
            .and_then(|t| a.duration.map(|d| (d - t).abs()))
            .unwrap_or(0.0);
        let b_diff = target
            .and_then(|t| b.duration.map(|d| (d - t).abs()))
            .unwrap_or(0.0);

        b_title_ok
            .cmp(&a_title_ok)
            .then_with(|| b_artist_ok.cmp(&a_artist_ok))
            .then_with(|| b_dur_ok.cmp(&a_dur_ok))
            .then_with(|| b_synced.cmp(&a_synced))
            .then_with(|| a_diff.total_cmp(&b_diff))
    });
}

fn artist_matches_loosely(returned: &str, expected_lower: &str) -> bool {
    let r = clean_artist_name(returned).to_ascii_lowercase();
    let e = expected_lower.trim();
    if r.is_empty() || e.is_empty() {
        return false;
    }
    if r == e {
        return true;
    }
    let r_prim = primary_artist(&r);
    let e_prim = primary_artist(e);
    if !r_prim.is_empty() && !e_prim.is_empty() && r_prim == e_prim {
        return true;
    }
    (r.len() >= 4 && e.contains(&r)) || (e.len() >= 4 && r.contains(e))
}

fn fetch_lrclib_search_json(agent: &Agent, q: &str) -> Option<Vec<LrcLibResponse>> {
    let body = agent
        .get("https://lrclib.net/api/search")
        .header("User-Agent", LRCLIB_USER_AGENT)
        .query("q", q)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()
        .ok()?;
    serde_json::from_str::<Vec<LrcLibResponse>>(&body).ok()
}

fn query_lrclib_search(
    agent: &Agent,
    artist: &str,
    title: &str,
    duration_secs: Option<u64>,
) -> Option<LyricsData> {
    let q = format!("{artist} {title}").trim().to_owned();
    if q.is_empty() {
        return None;
    }
    if let Some(mut list) = fetch_lrclib_search_json(agent, &q)
        && !list.is_empty()
    {
        rank_search_results(&mut list, artist, title, duration_secs);
        if let Some(found) = list
            .into_iter()
            .filter(|item| lrc_candidate_matches(item, artist, title, duration_secs))
            .find_map(response_to_lyrics)
        {
            return Some(found);
        }
    }

    // Fallback: search by clean track title alone when artist formatting differs (e.g. aliases/feat tags),
    // verifying that both track title, artist, and duration compatibility hold.
    let clean_t = title.trim();
    if !artist.trim().is_empty()
        && clean_t.chars().count() >= 4
        && let Some(mut list) = fetch_lrclib_search_json(agent, clean_t)
    {
        rank_search_results(&mut list, artist, clean_t, duration_secs);
        return list
            .into_iter()
            .filter(|item| lrc_candidate_matches(item, artist, clean_t, duration_secs))
            .find_map(response_to_lyrics);
    }
    None
}

fn response_to_lyrics(resp: LrcLibResponse) -> Option<LyricsData> {
    if let Some(synced) = resp.synced_lyrics {
        let lines = parse_lrc(&synced);
        if !lines.is_empty() {
            return Some(LyricsData::Synced(Arc::from(lines)));
        }
    }
    if let Some(plain) = resp.plain_lyrics {
        let lines: Vec<PlainLyricLine> = plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|text| PlainLyricLine {
                text: text.to_owned(),
                romaji: None,
                translation: None,
            })
            .collect();
        if !lines.is_empty() {
            return Some(LyricsData::Plain(Arc::from(lines)));
        }
    }
    None
}

fn strip_bracket_noise(s: &str, open: char, close: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find(open) {
        let before = &rest[..start];
        let after = &rest[start + open.len_utf8()..];
        let Some(end) = after.find(close) else {
            out.push_str(rest);
            rest = "";
            break;
        };
        let inside = &after[..end];
        let lower = inside.to_ascii_lowercase();
        let is_noise = [
            "official",
            "music video",
            "lyric",
            "audio",
            "visualizer",
            "remaster",
            "feat.",
            "ft.",
            "with ",
            "live",
            "acoustic",
            "radio edit",
            "single version",
            "explicit",
            "clean",
            "color coded",
            "hd",
            "hq",
            "4k",
            "prod.",
        ]
        .iter()
        .any(|kw| lower.contains(kw))
            || inside.trim().eq_ignore_ascii_case("mv")
            || lower.contains(" mv")
            || lower.contains("mv ")
            || lower.contains("full ver");
        out.push_str(before);
        if !is_noise {
            out.push(open);
            out.push_str(inside);
            out.push(close);
        }
        rest = &after[end + close.len_utf8()..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_title_noise(title: &str) -> String {
    let mut s = title.trim().to_owned();
    if let Some((head, _)) = s.split_once(" | ") {
        s = head.trim().to_owned();
    }
    s = strip_bracket_noise(&s, '(', ')');
    s = strip_bracket_noise(&s, '[', ']');
    s = strip_bracket_noise(&s, '【', '】');
    s = strip_bracket_noise(&s, '（', '）');

    let lower = s.to_ascii_lowercase();
    for marker in [
        " - remastered",
        " - remaster",
        " - single version",
        " - radio edit",
        " - official",
        " feat. ",
        " ft. ",
    ] {
        if let Some(idx) = lower.find(marker) {
            s.truncate(idx);
            break;
        }
    }
    s.trim().to_owned()
}

fn clean_artist_name(artist: &str) -> String {
    let mut s = artist.trim().to_owned();
    for suffix in [" - topic", " vevo", " official"] {
        if s.to_ascii_lowercase().ends_with(suffix) {
            let new_len = s.len().saturating_sub(suffix.len());
            s.truncate(new_len);
        }
    }
    if matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "unknown artist" | "unknown" | "various artists"
    ) {
        return String::new();
    }
    s.trim().to_owned()
}

fn primary_artist(artist: &str) -> String {
    let lower = artist.to_ascii_lowercase();
    let mut split_at = artist.len();
    for sep in [
        ", ", " & ", " / ", " x ", " × ", " feat. ", " ft. ", " with ",
    ] {
        if let Some(idx) = lower.find(sep) {
            split_at = split_at.min(idx);
        }
    }
    artist[..split_at].trim().to_owned()
}

fn split_artist_and_title(title: &str) -> Option<(String, String)> {
    for sep in [" - ", " – ", " — "] {
        if let Some((left, right)) = title.split_once(sep) {
            let a = clean_artist_name(left);
            let t = strip_title_noise(right);
            if !a.is_empty() && !t.is_empty() {
                return Some((a, t));
            }
        }
    }
    None
}

fn build_search_candidates(artist: &str, title: &str) -> Vec<(String, String)> {
    let clean_a = clean_artist_name(artist);
    let prim_a = primary_artist(&clean_a);
    let clean_t = strip_title_noise(title);
    let raw_t = title.trim().to_owned();

    let mut out = Vec::new();
    let mut push_unique = |a: String, t: String| {
        let a = a.trim().to_owned();
        let t = t.trim().to_owned();
        if t.is_empty() {
            return;
        }
        if !out.iter().any(|(ea, et)| ea == &a && et == &t) {
            out.push((a, t));
        }
    };

    if clean_a.is_empty()
        && let Some((split_a, split_t)) = split_artist_and_title(title)
    {
        push_unique(split_a.clone(), split_t.clone());
        let split_prim = primary_artist(&split_a);
        if split_prim != split_a {
            push_unique(split_prim, split_t);
        }
    }

    push_unique(clean_a.clone(), clean_t.clone());
    if !prim_a.is_empty() && prim_a != clean_a {
        push_unique(prim_a.clone(), clean_t.clone());
    }
    if raw_t != clean_t {
        push_unique(clean_a.clone(), raw_t);
    }
    if let Some((before_dash, _)) = clean_t.split_once(" - ") {
        let short_t = before_dash.trim();
        if !short_t.is_empty() && short_t != clean_t {
            push_unique(prim_a, short_t.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_cache_evicts_oldest_and_keeps_capacity() {
        let mut cache = BoundedCache::new(2);
        cache.insert("a", 1);
        cache.insert("b", 2);
        cache.insert("c", 3);
        assert_eq!(cache.get(&"a"), None);
        assert_eq!(cache.get(&"b"), Some(&2));
        assert_eq!(cache.get(&"c"), Some(&3));
        cache.insert("c", 30);
        assert_eq!(cache.order.len(), 2);
        assert_eq!(cache.get(&"c"), Some(&30));
    }

    #[test]
    fn parse_lrc_handles_multi_tags_and_sorts() {
        let lrc = "\
[ar:Artist]
[00:12.50][00:30.000]Chorus line
[00:05.2]Intro line
[00:08.00]
";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time_ms, 5200);
        assert_eq!(lines[0].text, "Intro line");
        assert_eq!(lines[1].time_ms, 12500);
        assert_eq!(lines[2].time_ms, 30000);
    }

    #[test]
    fn parse_lrc_parses_enhanced_word_timestamps() {
        let lrc = "[00:10.00]<00:10.00>Hello <00:10.50>karaoke <00:11.00>world";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello karaoke world");
        assert_eq!(lines[0].words.len(), 3);
        assert_eq!(lines[0].words[1].time_ms, 10500);
        assert_eq!(lines[0].words[1].text.trim(), "karaoke");
    }

    #[test]
    fn active_karaoke_computes_line_and_word_progress() {
        let lines = parse_lrc("[00:00.00]<00:00.00>La <00:01.00>la\n[00:02.00]Next line");
        let data = LyricsData::Synced(Arc::from(lines));
        let mid = active_karaoke(&data, 1000).expect("active line");
        assert_eq!(mid.text, "La la");
        assert!(mid.progress > 0.3 && mid.progress < 0.8);
        assert_eq!(mid.next_text, Some("Next line"));

        let next = active_karaoke(&data, 4000).expect("next line");
        assert_eq!(next.text, "Next line");
        assert!(next.progress > 0.4 && next.progress < 0.6);
    }

    #[test]
    fn romanize_handles_japanese_kanji_chinese_korean_arabic_and_skips_latin() {
        assert!(!has_non_latin_script("Hello World"));
        assert!(has_non_latin_script("こんにちは世界"));
        assert!(has_non_latin_script("مرحبا"));
        assert!(has_cjk_or_hangul("さくら"));
        assert_eq!(romanize_line("Hello World", false), None);

        let jp = romanize_line("このさきにであうどんなとも", true).expect("japanese kana romaji");
        assert!(jp.contains("kono") && jp.contains("saki"), "got: {jp}");
        let kata = romanize_line("シャイン・ロック", true).expect("katakana romaji");
        assert!(
            kata.contains("shain") && kata.contains("rokku"),
            "got: {kata}"
        );

        let zh = romanize_line("你好世界", false).expect("chinese romanization");
        assert!(zh.is_ascii() && !zh.is_empty(), "got: {zh}");

        let ko = romanize_line("사랑해요", false).expect("korean romanization");
        assert_eq!(ko, "saranghaeyo");
        assert_eq!(
            romanize_line("감사합니다 보고 싶어 빨리", false).as_deref(),
            Some("gamsahamnida bogo sipeo ppalli")
        );

        // Mixed Kanji+Kana in Japanese mode defers to Google `sl=ja` (`dt=rm`) instead of
        // emitting wrong Chinese Pinyin locally.
        assert_eq!(romanize_line("夜に駆ける", true), None);

        let song = vec![
            "夜に駆ける".to_owned(),
            "運命".to_owned(),
            "사랑해요".to_owned(),
        ];
        assert_eq!(detect_song_source_lang(&song), "ja");
        assert_eq!(detect_line_source_lang("運命", "ja"), "ja");
        assert_eq!(detect_line_source_lang("사랑해요", "ja"), "ko");

        let ar = romanize_line("مرحبا", false).expect("arabic romanization");
        assert!(ar.is_ascii() && !ar.is_empty(), "got: {ar}");
    }

    #[test]
    fn parse_google_translate_json_extracts_translation_and_romaji() {
        let payload = r#"[
            [
                ["Aku mencintaimu\n", "愛してる\n", null, "Aishiteru\n"],
                ["Selamanya", "ずっと", null, "Zutto"]
            ],
            null,
            "ja"
        ]"#;
        let (tr, rm) = parse_google_translate_json(payload);
        assert_eq!(tr.as_deref(), Some("Aku mencintaimu\nSelamanya"));
        assert_eq!(rm.as_deref(), Some("Aishiteru\nZutto"));
    }

    #[test]
    fn parse_google_translate_json_handles_combined_dt_t_dt_rm_shape() {
        // Real shape returned when `dt=t` and `dt=rm` are requested together: the first
        // element is the translation block, the second is a flat transliteration block.
        let payload = r#"[
            [
                ["⟪0⟫ Berlari di malam hari\n⟪1⟫ Seolah tenggelam", "⟪0⟫ 夜に駆ける\n⟪1⟫ 沈むように", null, null, 3],
                [null, null, null, "⟪0 ⟫ Yoru ni kakeru ⟪1 ⟫ shizumu yō ni"]
            ],
            null,
            "ja"
        ]"#;
        let (tr, rm) = parse_google_translate_json(payload);
        assert_eq!(
            tr.as_deref(),
            Some("⟪0⟫ Berlari di malam hari\n⟪1⟫ Seolah tenggelam")
        );
        assert_eq!(
            rm.as_deref(),
            Some("⟪0 ⟫ Yoru ni kakeru ⟪1 ⟫ shizumu yō ni")
        );
    }

    #[test]
    fn parse_lrc_sets_end_ms_on_instrumental_break_and_limits_karaoke_progress() {
        let lrc = "\
[00:10.00]Before solo
[00:14.00]
[00:40.00]After solo
";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].end_ms, Some(14_000));
        assert_eq!(lines[1].end_ms, None);

        let data = LyricsData::Synced(Arc::from(lines));
        let at_break = active_karaoke(&data, 15_000).expect("line before solo");
        assert_eq!(at_break.text, "Before solo");
        assert_eq!(at_break.progress, 1.0);
    }

    #[test]
    fn normalizes_noisy_linux_mpris_titles_and_multi_artists() {
        assert_eq!(
            strip_title_noise("Overdose (Official Music Video) [feat. Someone] | Channel"),
            "Overdose"
        );
        assert_eq!(
            strip_title_noise("Song (Night Version) (Remastered 2023)"),
            "Song (Night Version)"
        );
        assert_eq!(clean_artist_name("YOASOBI - Topic"), "YOASOBI");

        let from_youtube = build_search_candidates("", "Natori - Overdose (official audio)");
        assert_eq!(
            from_youtube[0],
            ("Natori".to_owned(), "Overdose".to_owned())
        );

        let multi = build_search_candidates("Artist A, Artist B", "Track Name (feat. Artist B)");
        assert!(multi.contains(&("Artist A, Artist B".to_owned(), "Track Name".to_owned())));
        assert!(multi.contains(&("Artist A".to_owned(), "Track Name".to_owned())));
    }

    #[test]
    fn search_ranking_prefers_synced_and_matching_duration() {
        let mut results = vec![
            LrcLibResponse {
                artist_name: Some("Tester".to_owned()),
                track_name: Some("Song".to_owned()),
                duration: Some(200.0),
                synced_lyrics: None,
                plain_lyrics: Some("Just plain lyrics".to_owned()),
            },
            LrcLibResponse {
                artist_name: Some("Tester".to_owned()),
                track_name: Some("Song".to_owned()),
                duration: Some(201.0),
                synced_lyrics: Some("[00:01.00]Synced line".to_owned()),
                plain_lyrics: None,
            },
        ];
        rank_search_results(&mut results, "Tester", "Song", None);
        assert!(results[0].synced_lyrics.is_some());
    }

    #[test]
    fn search_matcher_rejects_mismatched_title_artist_or_duration() {
        let wrong_artist = LrcLibResponse {
            artist_name: Some("Different Singer".to_owned()),
            track_name: Some("Idol".to_owned()),
            duration: Some(213.0),
            synced_lyrics: Some("[00:01.00]Wrong".to_owned()),
            plain_lyrics: None,
        };
        assert!(!lrc_candidate_matches(
            &wrong_artist,
            "YOASOBI",
            "Idol",
            Some(213)
        ));

        let wrong_dur = LrcLibResponse {
            artist_name: Some("YOASOBI".to_owned()),
            track_name: Some("Idol".to_owned()),
            duration: Some(90.0),
            synced_lyrics: Some("[00:01.00]TV Size".to_owned()),
            plain_lyrics: None,
        };
        assert!(!lrc_candidate_matches(
            &wrong_dur,
            "YOASOBI",
            "Idol",
            Some(213)
        ));

        let wrong_title = LrcLibResponse {
            artist_name: Some("YOASOBI".to_owned()),
            track_name: Some("Racing into the Night".to_owned()),
            duration: Some(213.0),
            synced_lyrics: Some("[00:01.00]Wrong track".to_owned()),
            plain_lyrics: None,
        };
        assert!(!lrc_candidate_matches(
            &wrong_title,
            "YOASOBI",
            "Idol",
            Some(213)
        ));

        let exact = LrcLibResponse {
            artist_name: Some("YOASOBI".to_owned()),
            track_name: Some("Idol (Official Audio)".to_owned()),
            duration: Some(214.0),
            synced_lyrics: Some("[00:01.00]Exact track".to_owned()),
            plain_lyrics: None,
        };
        assert!(lrc_candidate_matches(&exact, "YOASOBI", "Idol", Some(213)));
    }

    #[test]
    fn parse_indexed_translations_handles_multiline_sentences_and_spaces() {
        let raw = "⟪0⟫ Halo dunia\n⟪ 1 ⟫ Tunggu sebentar.\nTolong jangan pergi!\n⟪2⟫ Malam tiba dengan lembut";
        let parsed = parse_indexed_translations(raw, 3).expect("should align all 3 blocks");
        assert_eq!(parsed[0], "Halo dunia");
        assert_eq!(parsed[1], "Tunggu sebentar. Tolong jangan pergi!");
        assert_eq!(parsed[2], "Malam tiba dengan lembut");

        assert!(parse_indexed_translations("⟪0⟫ Only first line", 2).is_none());
    }

    #[test]
    fn partial_enrichment_fills_only_available_fields() {
        let base = LyricsData::Synced(Arc::from(vec![
            LyricLine {
                time_ms: 0,
                end_ms: None,
                text: "夜に駆ける".to_owned(),
                words: Vec::new(),
                romaji: None,
                translation: None,
            },
            LyricLine {
                time_ms: 1000,
                end_ms: None,
                text: "沈むように".to_owned(),
                words: Vec::new(),
                romaji: None,
                translation: None,
            },
        ]));
        let romajis = vec![Some("yoru ni kakeru".to_owned()), None];
        let translations = vec![Some("Running into the night".to_owned()), None];
        let out = apply_partial_enrichment(&base, &romajis, &translations).expect("synced");
        let LyricsData::Synced(lines) = out else {
            panic!("expected synced lyrics");
        };
        assert_eq!(lines[0].romaji.as_deref(), Some("yoru ni kakeru"));
        assert_eq!(
            lines[0].translation.as_deref(),
            Some("Running into the night")
        );
        assert_eq!(lines[1].romaji, None);
        assert_eq!(lines[1].translation, None);
    }

    #[test]
    fn indexed_query_tags_each_line() {
        let query = build_indexed_query(&[(0, "one"), (4, "two")]);
        assert_eq!(query, "⟪0⟫ one\n⟪1⟫ two");
    }

    #[test]
    fn parse_ttml_extracts_lines_words_and_entities() {
        let xml = r#"<tt itunes:timing="Word"><body><div><p begin="33.642" end="35.909"><span begin="33.642" end="33.958">Look</span> <span begin="33.958" end="34.278">at</span> <span begin="34.278" end="34.577">the</span> <span begin="34.577" end="35.909">stars&amp;sky</span></p><p begin="01:02.50" end="01:05.00">Hold on</p></div></body></tt>"#;
        let lines = parse_ttml(xml);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, 33_642);
        assert_eq!(lines[0].end_ms, Some(35_909));
        assert_eq!(lines[0].text, "Look at the stars&sky");
        assert_eq!(lines[0].words.len(), 4);
        assert_eq!(lines[0].words[3].text, "stars&sky");
        assert_eq!(lines[1].time_ms, 62_500);
        assert_eq!(lines[1].text, "Hold on");
    }

    #[test]
    fn decode_base64_str_decodes_qqmusic_lrc() {
        let encoded = "WzAwOjAwLjAwXVllbGxvdyAtIENvbGRwbGF5";
        assert_eq!(
            decode_base64_str(encoded).as_deref(),
            Some("[00:00.00]Yellow - Coldplay")
        );
    }
}
