use std::sync::Arc;

use egui::FontId;
use epaint::text::{FontInsert, FontPriority, InsertFontFamily};

use crate::platform::light as platform_light;
use crate::platform::light::{FontFamilyTarget, FontFileSpec, InstalledFont};

struct MmapFont(memmap2::Mmap);

impl AsRef<[u8]> for MmapFont {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

struct StaticFont(&'static [u8]);

impl AsRef<[u8]> for StaticFont {
    fn as_ref(&self) -> &[u8] {
        self.0
    }
}

const POPPINS_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Poppins-Regular.ttf");
const POPPINS_BOLD: &[u8] = include_bytes!("../../assets/fonts/Poppins-Bold.ttf");

fn bundled_poppins_regular() -> Arc<dyn AsRef<[u8]> + Send + Sync> {
    Arc::new(StaticFont(POPPINS_REGULAR))
}

fn bundled_poppins_bold() -> Arc<dyn AsRef<[u8]> + Send + Sync> {
    Arc::new(StaticFont(POPPINS_BOLD))
}

pub fn load_font_blob(path: &str) -> Option<Arc<dyn AsRef<[u8]> + Send + Sync>> {
    if let Ok(file) = std::fs::File::open(path) {
        // SAFETY: system font files are immutable during runtime; fallback to fs::read if mmap fails.
        if let Ok(mmap) = unsafe { memmap2::Mmap::map(&file) } {
            return Some(Arc::new(MmapFont(mmap)));
        }
    }
    std::fs::read(path)
        .ok()
        .map(|bytes| Arc::new(bytes) as Arc<dyn AsRef<[u8]> + Send + Sync>)
}

pub fn lyrics_bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(Arc::from("LyricsBold"))
}

pub fn lyrics_bold_font(size: f32) -> FontId {
    FontId::new(size, lyrics_bold_family())
}

pub fn ui_bold_font(size: f32) -> FontId {
    lyrics_bold_font(size)
}

fn insert_font_file_into_family(
    defs: &mut egui::FontDefinitions,
    family: &egui::FontFamily,
    insert_at_front: bool,
    key: String,
    blob: Arc<dyn AsRef<[u8]> + Send + Sync>,
    face_index: u32,
) {
    defs.font_data.insert(
        key.clone(),
        Arc::new(egui::FontData::from_blob(blob, face_index)),
    );
    if let Some(fam) = defs.families.get_mut(family) {
        if insert_at_front {
            fam.insert(0, key);
        } else {
            fam.push(key);
        }
    }
}

pub fn find_bold_sibling_font<'a>(
    installed: &'a [InstalledFont],
    selected_name: &str,
) -> Option<&'a InstalledFont> {
    let lower = selected_name.to_ascii_lowercase();
    let space_bold = format!("{lower} bold");
    let dash_bold = format!("{lower}-bold");
    installed
        .iter()
        .find(|f| {
            let n = f.name.to_ascii_lowercase();
            n == space_bold || n == dash_bold
        })
        .or_else(|| {
            installed
                .iter()
                .filter(|f| {
                    let n = f.name.to_ascii_lowercase();
                    n.starts_with(&lower) && n.contains("bold")
                })
                .min_by_key(|f| f.name.len())
        })
}

#[allow(dead_code)]
pub fn apply_configured_fonts(ctx: &egui::Context, font_name: &str) {
    apply_configured_fonts_with_options(ctx, font_name, true);
}

pub fn apply_configured_fonts_light(ctx: &egui::Context, font_name: &str) {
    apply_configured_fonts_with_options(ctx, font_name, false);
}

/// Lightweight single-font setup for auxiliary widgets such as the Windows taskbar monitor,
/// skipping bold and secondary fallback passes that duplicate font table state.
#[allow(dead_code)]
pub fn apply_taskbar_fonts_light(ctx: &egui::Context, font_name: &str) {
    let mut defs = egui::FontDefinitions::empty();
    defs.families
        .insert(egui::FontFamily::Proportional, Vec::new());
    let trimmed = font_name.trim();
    if !trimmed.is_empty()
        && !trimmed.eq_ignore_ascii_case("Poppins")
        && let Some(found) = platform_light::list_installed_fonts()
            .into_iter()
            .find(|f| f.name.eq_ignore_ascii_case(trimmed))
        && let Some(blob) = load_font_blob(&found.path)
    {
        insert_font_file_into_family(
            &mut defs,
            &egui::FontFamily::Proportional,
            true,
            "taskbar_font".to_owned(),
            blob,
            0u32,
        );
    } else {
        insert_font_file_into_family(
            &mut defs,
            &egui::FontFamily::Proportional,
            true,
            "poppins_regular".to_owned(),
            bundled_poppins_regular(),
            0u32,
        );
    }
    let prop_list = defs
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    defs.families.insert(egui::FontFamily::Monospace, prop_list);
    ctx.set_fonts(defs);
    ctx.all_styles_mut(|st| st.visuals.widgets.active.expansion = -1.5);
}

fn apply_configured_fonts_with_options(
    ctx: &egui::Context,
    font_name: &str,
    include_bold_lyrics: bool,
) {
    let mut defs = egui::FontDefinitions::empty();
    defs.families
        .insert(egui::FontFamily::Proportional, Vec::new());
    defs.families
        .insert(egui::FontFamily::Monospace, Vec::new());
    defs.families.insert(lyrics_bold_family(), Vec::new());

    let trimmed = font_name.trim();
    let mut user_selected_regular_fallback: Option<String> = None;
    let mut selected_custom = false;

    if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("Poppins") {
        let installed = platform_light::list_installed_fonts();
        if let Some(found) = installed
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(trimmed))
            && let Some(blob) = load_font_blob(&found.path)
        {
            selected_custom = true;
            let selected_is_bold = trimmed.to_ascii_lowercase().contains("bold");
            insert_font_file_into_family(
                &mut defs,
                &egui::FontFamily::Proportional,
                true,
                "user_selected_font".to_owned(),
                blob.clone(),
                0u32,
            );
            if selected_is_bold {
                if let Some(fam) = defs.families.get_mut(&lyrics_bold_family()) {
                    fam.push("user_selected_font".to_owned());
                }
            } else if let Some(bold_sib) = find_bold_sibling_font(&installed, trimmed)
                && let Some(bold_blob) = load_font_blob(&bold_sib.path)
            {
                insert_font_file_into_family(
                    &mut defs,
                    &lyrics_bold_family(),
                    false,
                    "user_selected_bold_font".to_owned(),
                    bold_blob,
                    0u32,
                );
            } else {
                user_selected_regular_fallback = Some("user_selected_font".to_owned());
            }
        }
    }

    if !selected_custom {
        insert_font_file_into_family(
            &mut defs,
            &egui::FontFamily::Proportional,
            true,
            "poppins_regular".to_owned(),
            bundled_poppins_regular(),
            0u32,
        );
        insert_font_file_into_family(
            &mut defs,
            &lyrics_bold_family(),
            true,
            "poppins_bold".to_owned(),
            bundled_poppins_bold(),
            0u32,
        );
    }

    // Always register the lightweight primary system Bold face for expanded headers, bold clock,
    // and notification titles even before heavy CJK bold lyric fonts are loaded lazily.
    let bold_specs = platform_light::bold_fallback_fonts();
    let bold_count = if include_bold_lyrics {
        bold_specs.len()
    } else {
        1
    };
    for spec in bold_specs.into_iter().take(bold_count) {
        if let Some(blob) = load_font_blob(&spec.path) {
            for &face_index in spec.face_indices {
                let name = if spec.face_indices.len() == 1 && face_index == 0 {
                    spec.name.clone()
                } else {
                    format!("{}_{}", spec.name, face_index)
                };
                let font_data = egui::FontData::from_blob(blob.clone(), face_index);
                defs.font_data.insert(name.clone(), Arc::new(font_data));
                if let Some(fam) = defs.families.get_mut(&lyrics_bold_family()) {
                    fam.push(name);
                }
            }
        }
    }
    if let Some(key) = user_selected_regular_fallback
        && let Some(fam) = defs.families.get_mut(&lyrics_bold_family())
    {
        fam.push(key);
    }

    for spec in platform_light::base_fallback_fonts() {
        let Some(blob) = load_font_blob(&spec.path) else {
            continue;
        };
        let target_families: &[egui::FontFamily] = match spec.family {
            FontFamilyTarget::Proportional | FontFamilyTarget::All => &[
                egui::FontFamily::Proportional,
                egui::FontFamily::Monospace,
                lyrics_bold_family(),
            ],
            FontFamilyTarget::Monospace => &[egui::FontFamily::Monospace],
            FontFamilyTarget::Both => {
                &[egui::FontFamily::Proportional, egui::FontFamily::Monospace]
            }
            FontFamilyTarget::Bold => &[lyrics_bold_family()],
        };
        for &face_index in spec.face_indices {
            let name = if spec.face_indices.len() == 1 && face_index == 0 {
                spec.name.clone()
            } else {
                format!("{}_{}", spec.name, face_index)
            };
            let font_data = egui::FontData::from_blob(blob.clone(), face_index);
            defs.font_data.insert(name.clone(), Arc::new(font_data));
            for fam_key in target_families {
                if let Some(fam) = defs.families.get_mut(fam_key) {
                    fam.push(name.clone());
                }
            }
        }
    }

    let prop_list = defs
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    defs.families.insert(egui::FontFamily::Monospace, prop_list);
    ctx.set_fonts(defs);
    ctx.all_styles_mut(|st| st.visuals.widgets.active.expansion = -1.5);
}

#[allow(dead_code)]
pub fn install_base_fallback_fonts(ctx: &egui::Context) {
    for mut spec in platform_light::base_fallback_fonts() {
        if spec.family == FontFamilyTarget::Proportional {
            // Also register system sans as fallback for LyricsBold so LyricsBold works even before
            // bold fonts are lazily loaded for music playback.
            spec.family = FontFamilyTarget::All;
        }
        load_font_spec(ctx, &spec, FontPriority::Lowest);
    }
}

pub fn load_font_spec(ctx: &egui::Context, spec: &FontFileSpec, priority: FontPriority) -> bool {
    let Some(blob) = load_font_blob(&spec.path) else {
        return false;
    };
    let mut families_base = match spec.family {
        FontFamilyTarget::Proportional => vec![InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority,
        }],
        FontFamilyTarget::Monospace => vec![InsertFontFamily {
            family: egui::FontFamily::Monospace,
            priority,
        }],
        FontFamilyTarget::Both => vec![
            InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority,
            },
            InsertFontFamily {
                family: egui::FontFamily::Monospace,
                priority,
            },
        ],
        FontFamilyTarget::Bold => vec![InsertFontFamily {
            family: lyrics_bold_family(),
            priority,
        }],
        FontFamilyTarget::All => vec![
            InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority,
            },
            InsertFontFamily {
                family: egui::FontFamily::Monospace,
                priority,
            },
            InsertFontFamily {
                family: lyrics_bold_family(),
                priority,
            },
        ],
    };
    if priority == FontPriority::Lowest {
        // Ensure fallback fonts also cover Monospace, LyricsBold, and ClockCustomFont
        for extra_fam in [
            egui::FontFamily::Proportional,
            egui::FontFamily::Monospace,
            lyrics_bold_family(),
            egui::FontFamily::Name(Arc::from("ClockCustomFont")),
        ] {
            if !families_base.iter().any(|f| f.family == extra_fam) {
                families_base.push(InsertFontFamily {
                    family: extra_fam,
                    priority,
                });
            }
        }
    }

    for &face_index in spec.face_indices {
        let name = if spec.face_indices.len() == 1 && face_index == 0 {
            spec.name.clone()
        } else {
            format!("{}_{}", spec.name, face_index)
        };
        let font_data = egui::FontData::from_blob(blob.clone(), face_index);
        ctx.add_font(FontInsert::new(&name, font_data, families_base.clone()));
    }
    true
}

/// Lazily loads CJK, Emoji, Symbol, and Thai fallback fonts into any `egui::Context`
/// whenever `text` contains non-Latin scripts so widgets/dock never render tofu `□□□`.
pub fn ensure_fallback_fonts_for_text(ctx: &egui::Context, text: &str) {
    if text.is_empty() || text.is_ascii() {
        return;
    }
    let mut need_jp_han = false;
    let mut need_kr = false;
    let mut need_emoji = false;
    let mut need_symbols = false;
    let mut need_thai = false;
    let mut need_arabic = false;
    let mut need_base_ext = false;
    for ch in text.chars() {
        let cp = ch as u32;
        if (0x3000..=0x30FF).contains(&cp)
            || (0x4E00..=0x9FFF).contains(&cp)
            || (0x3400..=0x4DBF).contains(&cp)
            || (0xF900..=0xFAFF).contains(&cp)
            || (0xFF00..=0xFFEF).contains(&cp)
        {
            need_jp_han = true;
        } else if (0xAC00..=0xD7AF).contains(&cp)
            || (0x1100..=0x11FF).contains(&cp)
            || (0x3130..=0x318F).contains(&cp)
        {
            need_kr = true;
        } else if (0x0E00..=0x0E7F).contains(&cp) {
            need_thai = true;
        } else if (0x0600..=0x06FF).contains(&cp)
            || (0x0750..=0x077F).contains(&cp)
            || (0xFB50..=0xFDFF).contains(&cp)
            || (0xFE70..=0xFEFF).contains(&cp)
        {
            need_arabic = true;
        } else if (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp) {
            need_emoji = true;
        } else if cp > 0x2000 && !ch.is_alphanumeric() {
            need_symbols = true;
        } else if cp >= 0x0080 {
            need_base_ext = true;
        }
    }
    if !(need_jp_han
        || need_kr
        || need_emoji
        || need_symbols
        || need_thai
        || need_arabic
        || need_base_ext)
    {
        return;
    }

    let id = egui::Id::unique("liebert_loaded_fallback_scripts_mask");
    let mut mask: u8 = ctx.data(|d| d.get_temp::<u8>(id)).unwrap_or(0);
    let mut changed = false;

    if need_base_ext && (mask & 0b0100_0000) == 0 {
        mask |= 0b0100_0000;
        changed = true;
        install_base_fallback_fonts(ctx);
    }
    if need_jp_han && (mask & 0b0000_0001) == 0 {
        mask |= 0b0000_0001;
        changed = true;
        for spec in platform_light::cjk_fallback_fonts_for(platform_light::CjkScript::JapaneseOrHan) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if need_kr && (mask & 0b0000_0010) == 0 {
        mask |= 0b0000_0010;
        changed = true;
        for spec in platform_light::cjk_fallback_fonts_for(platform_light::CjkScript::Korean) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if need_emoji && (mask & 0b0000_0100) == 0 {
        mask |= 0b0000_0100;
        changed = true;
        for spec in platform_light::extra_fallback_fonts_for(platform_light::ExtraScript::Emoji) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if need_symbols && (mask & 0b0000_1000) == 0 {
        mask |= 0b0000_1000;
        changed = true;
        for spec in platform_light::extra_fallback_fonts_for(platform_light::ExtraScript::Symbols) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if need_thai && (mask & 0b0001_0000) == 0 {
        mask |= 0b0001_0000;
        changed = true;
        for spec in platform_light::extra_fallback_fonts_for(platform_light::ExtraScript::Thai) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if need_arabic && (mask & 0b0010_0000) == 0 {
        mask |= 0b0010_0000;
        changed = true;
        for spec in platform_light::extra_fallback_fonts_for(platform_light::ExtraScript::Arabic) {
            load_font_spec(ctx, &spec, FontPriority::Lowest);
        }
    }
    if changed {
        ctx.data_mut(|d| d.insert_temp(id, mask));
    }
}

/// Resolves a user-selected font name (including `"Monospace"`, `"Proportional"`, or an
/// installed system font) into a `FontId` for a specific `egui::Context`, caching the load.
pub fn resolve_custom_font_id(ctx: &egui::Context, font_name: &str, size: f32) -> FontId {
    let trimmed = font_name.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("Proportional")
        || trimmed.eq_ignore_ascii_case("Default")
        || trimmed.eq_ignore_ascii_case("Poppins")
    {
        return FontId::proportional(size);
    }
    if trimmed.eq_ignore_ascii_case("Monospace") || trimmed.eq_ignore_ascii_case("Mono") {
        return FontId::monospace(size);
    }
    if trimmed.eq_ignore_ascii_case("Bold") {
        return lyrics_bold_font(size);
    }
    let cache_id = egui::Id::unique("liebert_custom_widget_font_name");
    let loaded_name: Option<String> = ctx.data(|d| d.get_temp(cache_id));
    let fam_name = "ClockCustomFont";
    if loaded_name.as_deref() != Some(trimmed) {
        let installed = platform_light::list_installed_fonts();
        let needle = trimmed.to_ascii_lowercase();
        if let Some(found) = installed
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(trimmed))
            .or_else(|| installed.iter().find(|f| f.name.to_ascii_lowercase().contains(&needle)))
            && let Some(blob) = load_font_blob(&found.path)
        {
            let font_data = egui::FontData::from_blob(blob, 0);
            ctx.add_font(FontInsert::new(
                "clock_custom_font_face",
                font_data,
                vec![InsertFontFamily {
                    family: egui::FontFamily::Name(Arc::from(fam_name)),
                    priority: FontPriority::Highest,
                }],
            ));
            ctx.data_mut(|d| d.insert_temp(cache_id, trimmed.to_owned()));
            return FontId::new(size, egui::FontFamily::Name(Arc::from(fam_name)));
        }
        ctx.data_mut(|d| d.insert_temp(cache_id, format!("__missing:{trimmed}")));
        return FontId::proportional(size);
    }
    if loaded_name.as_deref() == Some(trimmed) {
        FontId::new(size, egui::FontFamily::Name(Arc::from(fam_name)))
    } else {
        FontId::proportional(size)
    }
}
