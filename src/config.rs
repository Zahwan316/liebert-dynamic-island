use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum IdleDisplayMode {
    #[default]
    Auto,
    Mascot,
    Clock,
    Lyrics,
    NextEvent,
    Pomodoro,
    System,
    Battery,
    Minimal,
    Custom,
}

impl IdleDisplayMode {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::Mascot,
        Self::Clock,
        Self::Lyrics,
        Self::NextEvent,
        Self::Pomodoro,
        Self::System,
        Self::Battery,
        Self::Minimal,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Lyrics -> Clock)",
            Self::Mascot => "Mascot (Eye Tracking)",
            Self::Clock => "Clock",
            Self::Lyrics => "Lyrics / Now Playing",
            Self::NextEvent => "Next Calendar Event",
            Self::Pomodoro => "Pomodoro Timer",
            Self::System => "System & FPS Monitor",
            Self::Battery => "Battery",
            Self::Minimal => "Minimal Dot",
            Self::Custom => "Custom Icon & Label",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum IdlePillModule {
    Mascot,
    Clock,
    Battery,
    Temperature,
    Usage,
    Fps,
    Network,
    Pomodoro,
    Music,
    NextEvent,
    Todo,
    CustomText,
}

impl IdlePillModule {
    pub const ALL: [Self; 12] = [
        Self::Mascot,
        Self::Clock,
        Self::Battery,
        Self::Temperature,
        Self::Usage,
        Self::Fps,
        Self::Network,
        Self::Pomodoro,
        Self::Music,
        Self::NextEvent,
        Self::Todo,
        Self::CustomText,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mascot => "Mascot",
            Self::Clock => "Clock",
            Self::Battery => "Battery",
            Self::Temperature => "Temperature",
            Self::Usage => "CPU & RAM",
            Self::Fps => "FPS",
            Self::Network => "Network",
            Self::Pomodoro => "Timer",
            Self::Music => "Now Playing",
            Self::NextEvent => "Next Event",
            Self::Todo => "Tasks",
            Self::CustomText => "Custom Text",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DesktopClockLayout {
    #[default]
    Minimal,
    Stacked,
    SplitCard,
    Editorial,
    CompactPill,
    DateFocus,
    GlassBanner,
    VerticalBadge,
}

impl DesktopClockLayout {
    pub const ALL: [Self; 8] = [
        Self::Minimal,
        Self::Stacked,
        Self::SplitCard,
        Self::Editorial,
        Self::CompactPill,
        Self::DateFocus,
        Self::GlassBanner,
        Self::VerticalBadge,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Stacked => "Stacked Big",
            Self::SplitCard => "Split Card",
            Self::Editorial => "Editorial",
            Self::CompactPill => "Compact Pill",
            Self::DateFocus => "Date Focus",
            Self::GlassBanner => "Glass Banner",
            Self::VerticalBadge => "Vertical Badge",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetTheme {
    #[default]
    Auto,
    FrostedGlass,
    ObsidianMatte,
    PorcelainLight,
    MidnightIndigo,
    EmeraldSlate,
    AmberWarmth,
    CyberGrid,
    NordicIce,
    RoseVelvet,
}

impl WidgetTheme {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::FrostedGlass,
        Self::ObsidianMatte,
        Self::PorcelainLight,
        Self::MidnightIndigo,
        Self::EmeraldSlate,
        Self::AmberWarmth,
        Self::CyberGrid,
        Self::NordicIce,
        Self::RoseVelvet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FrostedGlass => "Frosted Glass",
            Self::Auto => "Follow Island",
            Self::ObsidianMatte => "Obsidian Matte",
            Self::PorcelainLight => "Porcelain Light",
            Self::MidnightIndigo => "Midnight Indigo",
            Self::EmeraldSlate => "Emerald Slate",
            Self::AmberWarmth => "Amber Warmth",
            Self::CyberGrid => "Cyber Grid",
            Self::NordicIce => "Nordic Ice",
            Self::RoseVelvet => "Rose Velvet",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetDateStyle {
    #[default]
    FullDate,
    ShortDayMonth,
    NumericSlash,
    IsoDate,
    WeekdayOnly,
    MonthDayBadge,
}

impl WidgetDateStyle {
    pub const ALL: [Self; 6] = [
        Self::FullDate,
        Self::ShortDayMonth,
        Self::NumericSlash,
        Self::IsoDate,
        Self::WeekdayOnly,
        Self::MonthDayBadge,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FullDate => "Full (Mon, Dec 06)",
            Self::ShortDayMonth => "Short (06 Dec)",
            Self::NumericSlash => "Numeric (06/12/2026)",
            Self::IsoDate => "ISO (2026-12-06)",
            Self::WeekdayOnly => "Weekday (Sunday)",
            Self::MonthDayBadge => "Calendar Badge",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetVisualizerLayout {
    #[default]
    BarsClassic,
    MirrorWave,
    OrbitalPulse,
    MinimalPill,
    AuroraWave,
    RingCover,
}

impl WidgetVisualizerLayout {
    pub const ALL: [Self; 6] = [
        Self::BarsClassic,
        Self::MirrorWave,
        Self::OrbitalPulse,
        Self::MinimalPill,
        Self::AuroraWave,
        Self::RingCover,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BarsClassic => "Classic Bars",
            Self::MirrorWave => "Mirror Wave",
            Self::OrbitalPulse => "Orbital Pulse",
            Self::MinimalPill => "Minimal Pill",
            Self::AuroraWave => "Aurora Wave (end4)",
            Self::RingCover => "Ring Cover (end4)",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetCalendarLayout {
    #[default]
    TodaySplit,
    MonthGrid,
    AgendaCompact,
    WeekStrip,
}

impl WidgetCalendarLayout {
    pub const ALL: [Self; 4] = [
        Self::TodaySplit,
        Self::MonthGrid,
        Self::AgendaCompact,
        Self::WeekStrip,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TodaySplit => "Today Split",
            Self::MonthGrid => "Month Grid",
            Self::AgendaCompact => "Agenda List",
            Self::WeekStrip => "Week Strip",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetControlsLayout {
    #[default]
    ControlDeck,
    CompactToggles,
    SliderFocus,
    MinimalBar,
}

impl WidgetControlsLayout {
    pub const ALL: [Self; 4] = [
        Self::ControlDeck,
        Self::CompactToggles,
        Self::SliderFocus,
        Self::MinimalBar,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ControlDeck => "Control Deck",
            Self::CompactToggles => "Compact Toggles",
            Self::SliderFocus => "Sliders & Media",
            Self::MinimalBar => "Minimal Bar",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockTheme {
    #[default]
    Auto,
    MacOSGlass,
    Modernize,
    NotchPill,
    MacOSSonoma,
    MinimalMatte,
    ObsidianSmoke,
    NordicFrost,
    RoseQuartz,
    CyberNeon,
    EmeraldMist,
    WarmSand,
}

impl DockTheme {
    pub const ALL: [Self; 12] = [
        Self::Auto,
        Self::MacOSGlass,
        Self::Modernize,
        Self::NotchPill,
        Self::MacOSSonoma,
        Self::MinimalMatte,
        Self::ObsidianSmoke,
        Self::NordicFrost,
        Self::RoseQuartz,
        Self::CyberNeon,
        Self::EmeraldMist,
        Self::WarmSand,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MacOSGlass => "macOS Glass",
            Self::Modernize => "Modernize (Quickshell)",
            Self::NotchPill => "Notch Pill",
            Self::Auto => "Follow Island",
            Self::MacOSSonoma => "macOS Sonoma",
            Self::MinimalMatte => "Minimal Matte",
            Self::ObsidianSmoke => "Obsidian Smoke",
            Self::NordicFrost => "Nordic Frost",
            Self::RoseQuartz => "Rose Quartz",
            Self::CyberNeon => "Cyber Neon",
            Self::EmeraldMist => "Emerald Mist",
            Self::WarmSand => "Warm Sand",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockLayoutStyle {
    #[default]
    MinimalDark,
    MacOsFloating,
    Windows11Taskbar,
    SplitIsland,
    UbuntuEdge,
    MinimalCapsule,
    CommandDeck,
    NotchBay,
    BentoTiles,
    CyberRail,
    CompactShelf,
    IslandGroups,
    MediaFocus,
    TrayCluster,
    IconGarden,
    NotchRibbon,
    ActiveLedge,
    QuietCapsule,
    SignalRail,
    Workbench,
    CompactStack,
}

impl DockLayoutStyle {
    pub const ALL: [Self; 21] = [
        Self::MinimalDark,
        Self::MacOsFloating,
        Self::Windows11Taskbar,
        Self::SplitIsland,
        Self::UbuntuEdge,
        Self::MinimalCapsule,
        Self::CommandDeck,
        Self::NotchBay,
        Self::BentoTiles,
        Self::CyberRail,
        Self::CompactShelf,
        Self::IslandGroups,
        Self::MediaFocus,
        Self::TrayCluster,
        Self::IconGarden,
        Self::NotchRibbon,
        Self::ActiveLedge,
        Self::QuietCapsule,
        Self::SignalRail,
        Self::Workbench,
        Self::CompactStack,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MinimalDark => "0. Minimalism Dark",
            Self::MacOsFloating => "1. macOS Floating",
            Self::Windows11Taskbar => "2. Windows 11 Bar",
            Self::SplitIsland => "3. Split Island",
            Self::UbuntuEdge => "4. Ubuntu Edge Strip",
            Self::MinimalCapsule => "5. Minimal Capsule",
            Self::CommandDeck => "6. Command Deck",
            Self::NotchBay => "7. Notch Bay",
            Self::BentoTiles => "8. Bento Tiles",
            Self::CyberRail => "9. Cyber Rail",
            Self::CompactShelf => "10. Compact Shelf",
            Self::IslandGroups => "11. Island Groups",
            Self::MediaFocus => "12. Media Focus",
            Self::TrayCluster => "13. Tray Cluster",
            Self::IconGarden => "14. Icon Garden",
            Self::NotchRibbon => "15. Notch Ribbon",
            Self::ActiveLedge => "16. Active Ledge",
            Self::QuietCapsule => "17. Quiet Capsule",
            Self::SignalRail => "18. Signal Rail",
            Self::Workbench => "19. Workbench",
            Self::CompactStack => "20. Compact Stack",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockPosition {
    #[default]
    Bottom,
    Left,
    Right,
}

impl DockPosition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockLauncherIcon {
    #[default]
    DefaultGrid,
    OsLogo,
    Compass,
    Layers,
    Command,
}

impl DockLauncherIcon {
    pub const ALL: [Self; 5] = [
        Self::DefaultGrid,
        Self::OsLogo,
        Self::Compass,
        Self::Layers,
        Self::Command,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DefaultGrid => "Default Grid",
            Self::OsLogo => "OS Logo",
            Self::Compass => "Launchpad",
            Self::Layers => "Stack",
            Self::Command => "Action",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockAllAppsGrouping {
    #[default]
    ByCategory,
    Alphabetical,
}

impl DockAllAppsGrouping {
    pub fn label(self) -> &'static str {
        match self {
            Self::ByCategory => "By Function",
            Self::Alphabetical => "A - Z",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockPopupPosition {
    #[default]
    AboveDock,
    CenterScreen,
    TopLeft,
    TopCenter,
    TopRight,
    LeftCenter,
    RightCenter,
    BottomLeft,
    BottomRight,
    AboveLeft,
    AboveRight,
    NearTopBar,
}

impl DockPopupPosition {
    pub const ALL: [Self; 12] = [
        Self::AboveDock,
        Self::CenterScreen,
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::LeftCenter,
        Self::RightCenter,
        Self::BottomLeft,
        Self::BottomRight,
        Self::AboveLeft,
        Self::AboveRight,
        Self::NearTopBar,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AboveDock => "Above Dock",
            Self::CenterScreen => "Center Screen",
            Self::TopLeft => "Top Left",
            Self::TopCenter => "Top Center",
            Self::TopRight => "Top Right",
            Self::LeftCenter => "Left Center",
            Self::RightCenter => "Right Center",
            Self::BottomLeft => "Bottom Left",
            Self::BottomRight => "Bottom Right",
            Self::AboveLeft => "Above Dock (Left)",
            Self::AboveRight => "Above Dock (Right)",
            Self::NearTopBar => "Under Island",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetLyricLayout {
    #[default]
    KaraokeStage,
    DualLine,
    CompactLine,
    MinimalBar,
    WordByWordPop,
}

impl WidgetLyricLayout {
    pub const ALL: [Self; 5] = [
        Self::KaraokeStage,
        Self::DualLine,
        Self::CompactLine,
        Self::MinimalBar,
        Self::WordByWordPop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::KaraokeStage => "Karaoke Stage",
            Self::DualLine => "Dual Line",
            Self::CompactLine => "Compact Line",
            Self::MinimalBar => "Minimal Bar",
            Self::WordByWordPop => "Word by Word (Pop)",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetTextAlign {
    Left,
    #[default]
    Center,
    Right,
}

impl WidgetTextAlign {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum WidgetColorSource {
    #[default]
    Settings,
    Wallpaper,
    MediaPlayer,
}

impl WidgetColorSource {
    pub const ALL: [Self; 3] = [Self::Settings, Self::Wallpaper, Self::MediaPlayer];

    pub fn label(self) -> &'static str {
        match self {
            Self::Settings => "Settings",
            Self::Wallpaper => "Wallpaper",
            Self::MediaPlayer => "Media Player",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockColorMode {
    #[default]
    Auto,
    Dark,
    Light,
}

impl DockColorMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DockAllAppsLayout {
    GroupedGrid,
    GroupedList,
    CompactGrid,
    #[default]
    MinimalBento,
}

impl DockAllAppsLayout {
    pub const ALL: [Self; 4] = [
        Self::GroupedGrid,
        Self::GroupedList,
        Self::CompactGrid,
        Self::MinimalBento,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::GroupedGrid => "Grid",
            Self::GroupedList => "List",
            Self::CompactGrid => "Compact",
            Self::MinimalBento => "Bento",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockPinnedApp {
    pub name: String,
    pub exec: String,
    #[serde(default)]
    pub icon_name: String,
    #[serde(default)]
    pub wm_class: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum IdlePillIcon {
    #[default]
    Spark,
    Clock,
    Battery,
    Cpu,
    Gpu,
    MusicNote,
    Calendar,
    Timer,
    Microphone,
    Camera,
    Heart,
    Star,
    Bolt,
    Flame,
    Leaf,
    Crown,
    Monitor,
    Gamepad,
}

impl IdlePillIcon {
    pub const ALL: [Self; 18] = [
        Self::Spark,
        Self::Clock,
        Self::Battery,
        Self::Cpu,
        Self::Gpu,
        Self::MusicNote,
        Self::Calendar,
        Self::Timer,
        Self::Microphone,
        Self::Camera,
        Self::Heart,
        Self::Star,
        Self::Bolt,
        Self::Flame,
        Self::Leaf,
        Self::Crown,
        Self::Monitor,
        Self::Gamepad,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Spark => "Spark",
            Self::Clock => "Clock",
            Self::Battery => "Battery",
            Self::Cpu => "CPU",
            Self::Gpu => "GPU",
            Self::MusicNote => "Music",
            Self::Calendar => "Calendar",
            Self::Timer => "Timer",
            Self::Microphone => "Microphone",
            Self::Camera => "Camera",
            Self::Heart => "Heart",
            Self::Star => "Star",
            Self::Bolt => "Bolt",
            Self::Flame => "Flame",
            Self::Leaf => "Leaf",
            Self::Crown => "Crown",
            Self::Monitor => "Monitor",
            Self::Gamepad => "Gamepad",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum LyricLayout {
    #[default]
    Default,
    Mirrored,
    StackedHero,
    CenteredStage,
    CinemaWide,
    MinimalFocus,
    VinylDeck,
    CompactCard,
}

impl LyricLayout {
    pub const ALL: [Self; 8] = [
        Self::Default,
        Self::Mirrored,
        Self::StackedHero,
        Self::CenteredStage,
        Self::CinemaWide,
        Self::MinimalFocus,
        Self::VinylDeck,
        Self::CompactCard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default (Split)",
            Self::Mirrored => "Mirrored Split",
            Self::StackedHero => "Stacked Hero",
            Self::CenteredStage => "Centered Stage",
            Self::CinemaWide => "Cinema Wide",
            Self::MinimalFocus => "Minimal Focus",
            Self::VinylDeck => "Vinyl Turntable",
            Self::CompactCard => "Compact Strip",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum KaraokeLyricMode {
    #[default]
    Original,
    Romaji,
    Translate,
}

impl KaraokeLyricMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Romaji => "Romaji",
            Self::Translate => "Translate",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BackgroundMaterial {
    #[default]
    Solid,
    Acrylic,
    FrostedGlass,
    LiquidGlass,
    Glassmorphism,
}

impl BackgroundMaterial {
    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Acrylic => "Acrylic",
            Self::FrostedGlass => "Frosted Glass",
            Self::LiquidGlass => "Liquid Glass",
            Self::Glassmorphism => "Glassmorphism",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskbarFormat {
    #[default]
    CompactText,
    IconValue,
    MiniBar,
}

impl TaskbarFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::CompactText => "Text",
            Self::IconValue => "Icon",
            Self::MiniBar => "Bar",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskbarPosition {
    #[default]
    LeftOfTray,
    RightOfTray,
    TopOfTaskbar,
}

impl TaskbarPosition {
    pub fn label(self) -> &'static str {
        match self {
            Self::LeftOfTray => "Left",
            Self::RightOfTray => "Right",
            Self::TopOfTaskbar => "Top",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SliderShape {
    #[default]
    Pixel,
    Google,
    Heart,
    Comet,
    Hearts,
    Wave,
    Star,
    Diamond,
    Bolt,
    Circle,
    Ring,
    Spark,
    Bubble,
    Flame,
    Leaf,
    Crown,
}

impl SliderShape {
    pub const ALL: [Self; 16] = [
        Self::Pixel,
        Self::Google,
        Self::Heart,
        Self::Comet,
        Self::Hearts,
        Self::Wave,
        Self::Star,
        Self::Diamond,
        Self::Bolt,
        Self::Circle,
        Self::Ring,
        Self::Spark,
        Self::Bubble,
        Self::Flame,
        Self::Leaf,
        Self::Crown,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pixel => "Pixel",
            Self::Google => "Google",
            Self::Heart => "Heart",
            Self::Comet => "Comet",
            Self::Hearts => "Hearts",
            Self::Wave => "Wave",
            Self::Star => "Star",
            Self::Diamond => "Diamond",
            Self::Bolt => "Bolt",
            Self::Circle => "Circle",
            Self::Ring => "Ring",
            Self::Spark => "Spark",
            Self::Bubble => "Bubble",
            Self::Flame => "Flame",
            Self::Leaf => "Leaf",
            Self::Crown => "Crown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub scale: f32,
    pub idle_width: f32,
    pub expanded_width: f32,
    pub auto_width: bool,
    pub top_offset_px: f32,
    pub notch_dock_mode: bool,
    pub collapse_timeout_secs: u64,
    pub hover_delay_ms: u64,
    pub tab_switch_delay_ms: u64,
    pub auto_hide_when_idle: bool,
    pub auto_hide_delay_secs: u64,
    pub hide_in_fullscreen: bool,
    pub hide_in_windowed_fullscreen: bool,
    pub fullscreen_peek: bool,
    pub fullscreen_keep_visible_in_games: bool,
    pub fullscreen_excluded_apps: Vec<String>,
    pub idle_display: IdleDisplayMode,
    pub system_pill_show_fps_in_games: bool,
    pub pill_show_privacy_indicators: bool,
    pub show_idle_mascot: bool,
    pub idle_mascot_gap: f32,
    pub swap_pill_mascot_cover: bool,
    pub idle_custom_text: String,
    pub idle_custom_icon: IdlePillIcon,
    pub idle_custom_modules: Vec<IdlePillModule>,
    pub desktop_clock_enabled: bool,
    pub desktop_clock_x: f32,
    pub desktop_clock_y: f32,
    pub desktop_clock_layout: DesktopClockLayout,
    pub desktop_clock_scale: f32,
    pub desktop_clock_show_date: bool,
    pub desktop_clock_show_seconds: bool,
    pub desktop_clock_show_background: bool,
    pub desktop_clock_locked: bool,
    pub desktop_clock_date_style: WidgetDateStyle,
    pub desktop_clock_custom_text: String,
    pub desktop_clock_custom_font: String,
    pub desktop_clock_custom_color: [u8; 3],
    pub widget_theme: WidgetTheme,
    pub widget_remove_border: bool,
    pub widget_blur_enabled: bool,
    pub widget_blur_strength: f32,
    pub widget_visualizer_enabled: bool,
    pub widget_visualizer_layout: WidgetVisualizerLayout,
    pub widget_visualizer_scale: f32,
    pub widget_visualizer_show_background: bool,
    pub widget_visualizer_x: f32,
    pub widget_visualizer_y: f32,
    pub widget_calendar_enabled: bool,
    pub widget_calendar_layout: WidgetCalendarLayout,
    pub widget_calendar_show_all_dates: bool,
    pub widget_calendar_scale: f32,
    pub widget_calendar_show_background: bool,
    pub widget_calendar_custom_bg_enabled: bool,
    pub widget_calendar_custom_bg_color: [u8; 4],
    pub widget_calendar_x: f32,
    pub widget_calendar_y: f32,
    pub widget_clock_custom_bg_enabled: bool,
    pub widget_clock_custom_bg_color: [u8; 4],
    pub widget_controls_enabled: bool,
    pub widget_controls_layout: WidgetControlsLayout,
    pub widget_controls_scale: f32,
    pub widget_controls_show_background: bool,
    pub widget_controls_custom_bg_enabled: bool,
    pub widget_controls_custom_bg_color: [u8; 4],
    pub widget_controls_x: f32,
    pub widget_controls_y: f32,
    pub widget_lyric_enabled: bool,
    pub widget_lyric_layout: WidgetLyricLayout,
    pub widget_lyric_text_align: WidgetTextAlign,
    pub widget_lyric_scale: f32,
    pub widget_lyric_show_background: bool,
    pub widget_lyric_custom_bg_enabled: bool,
    pub widget_lyric_custom_bg_color: [u8; 4],
    pub widget_lyric_x: f32,
    pub widget_lyric_y: f32,
    pub widget_visualizer_custom_bg_enabled: bool,
    pub widget_visualizer_custom_bg_color: [u8; 4],
    pub widget_stack_horizontal: bool,
    pub widget_gap: f32,
    pub widget_color_source: WidgetColorSource,
    pub dock_enabled: bool,
    pub dock_position: DockPosition,
    pub dock_edge_margin: f32,
    pub dock_auto_hide: bool,
    pub dock_auto_hide_delay_ms: u64,
    pub dock_icon_size: f32,
    pub dock_corner_radius: f32,
    pub dock_theme: DockTheme,
    pub dock_layout_style: DockLayoutStyle,
    pub dock_color_mode: DockColorMode,
    pub dock_blur_enabled: bool,
    pub dock_blur_strength: f32,
    pub dock_animation_enabled: bool,
    pub dock_magnification: f32,
    pub dock_padding: f32,
    pub dock_item_margin: f32,
    pub dock_show_previews: bool,
    pub dock_show_tray: bool,
    pub dock_show_media: bool,
    pub dock_launcher_icon: DockLauncherIcon,
    pub dock_all_apps_grouping: DockAllAppsGrouping,
    pub dock_popup_position: DockPopupPosition,
    pub dock_sync_windows_taskbar: bool,
    pub dock_all_apps_layout: DockAllAppsLayout,
    pub dock_color_source: WidgetColorSource,
    pub dock_pinned_apps: Vec<DockPinnedApp>,
    pub clock_timezone: String,
    pub clock_24h: bool,
    pub clock_show_seconds: bool,
    pub bg_color: [u8; 4],
    pub custom_card_bg_enabled: bool,
    pub custom_card_bg_color: [u8; 4],
    pub background_material: BackgroundMaterial,
    pub accent_color: [u8; 3],
    pub text_color: [u8; 3],
    pub theme_mode: ThemeMode,
    pub custom_themes: Vec<CustomTheme>,
    pub border_alpha: u8,
    pub corner_radius: u8,
    pub font_name: String,
    pub text_align: TextAlign,
    pub show_notifications: bool,
    pub notification_sound: bool,
    pub auto_update: bool,
    pub show_lyrics: bool,
    pub lyric_layout: LyricLayout,
    pub lyrics_black_background: bool,
    #[serde(alias = "compact_lyrics_album_background")]
    pub expanded_lyrics_album_background: bool,
    pub lyrics_album_blur: u8,
    pub lyrics_album_dim: u8,
    pub pill_album_cover_color: bool,
    pub dynamic_album_color: bool,
    pub show_pill_translation: bool,
    pub slider_shape: SliderShape,
    pub karaoke_lyrics: bool,
    pub karaoke_lyric_mode: KaraokeLyricMode,
    pub karaoke_animation: KaraokeAnimation,
    pub lyric_line_transition: LyricLineTransition,
    pub lyric_source: LyricSource,
    pub romaji_lyrics: bool,
    pub translate_lyrics: bool,
    pub lyric_translate_lang: String,
    pub lyric_offset_ms: i64,
    pub show_todo: bool,
    pub show_calendar: bool,
    pub show_pomodoro: bool,
    pub show_battery: bool,
    pub show_game_guide: bool,
    pub start_with_os: bool,
    pub reduced_motion: bool,
    pub pomodoro_focus_mins: u64,
    pub pomodoro_short_break_mins: u64,
    pub pomodoro_long_break_mins: u64,
    pub google_calendar_ics_url: String,
    pub taskbar_monitor_enabled: bool,
    pub taskbar_show_cpu: bool,
    pub taskbar_show_ram: bool,
    pub taskbar_show_disk: bool,
    pub taskbar_show_network: bool,
    pub taskbar_show_battery: bool,
    pub taskbar_format: TaskbarFormat,
    pub taskbar_position: TaskbarPosition,
    pub taskbar_interval_ms: u64,
    pub battery_low_alerts: bool,
    pub battery_warn_pct: u8,
    pub battery_critical_pct: u8,
    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub discord_redirect_uri: String,
    pub discord_access_token: String,
    pub discord_username: String,
    pub discord_auto_link: bool,
    pub show_discord_tab: bool,
    pub google_oauth_client_id: String,
    pub google_oauth_client_secret: String,
    pub google_oauth_redirect_uri: String,
    pub google_oauth_refresh_token: String,
    pub google_oauth_email: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scale: 1.0,
            idle_width: 140.0,
            expanded_width: 390.0,
            auto_width: false,
            top_offset_px: 10.0,
            notch_dock_mode: true,
            collapse_timeout_secs: 5,
            hover_delay_ms: 200,
            tab_switch_delay_ms: 120,
            auto_hide_when_idle: false,
            auto_hide_delay_secs: 5,
            hide_in_fullscreen: true,
            hide_in_windowed_fullscreen: true,
            fullscreen_peek: false,
            fullscreen_keep_visible_in_games: false,
            fullscreen_excluded_apps: Vec::new(),
            idle_display: IdleDisplayMode::Auto,
            system_pill_show_fps_in_games: true,
            pill_show_privacy_indicators: true,
            show_idle_mascot: true,
            idle_mascot_gap: 7.0,
            swap_pill_mascot_cover: false,
            idle_custom_text: "Liebert".to_owned(),
            idle_custom_icon: IdlePillIcon::Spark,
            idle_custom_modules: vec![
                IdlePillModule::Mascot,
                IdlePillModule::Clock,
                IdlePillModule::Battery,
                IdlePillModule::Temperature,
            ],
            desktop_clock_enabled: false,
            desktop_clock_x: 48.0,
            desktop_clock_y: 64.0,
            desktop_clock_layout: DesktopClockLayout::Minimal,
            desktop_clock_scale: 1.0,
            desktop_clock_show_date: true,
            desktop_clock_show_seconds: false,
            desktop_clock_show_background: true,
            desktop_clock_locked: false,
            desktop_clock_date_style: WidgetDateStyle::FullDate,
            desktop_clock_custom_text: String::new(),
            desktop_clock_custom_font: String::new(),
            desktop_clock_custom_color: [190, 204, 230],
            widget_theme: WidgetTheme::Auto,
            widget_remove_border: false,
            widget_blur_enabled: true,
            widget_blur_strength: 0.75,
            widget_visualizer_enabled: false,
            widget_visualizer_layout: WidgetVisualizerLayout::BarsClassic,
            widget_visualizer_scale: 1.0,
            widget_visualizer_show_background: true,
            widget_visualizer_x: 48.0,
            widget_visualizer_y: 176.0,
            widget_calendar_enabled: false,
            widget_calendar_layout: WidgetCalendarLayout::MonthGrid,
            widget_calendar_show_all_dates: true,
            widget_calendar_scale: 1.0,
            widget_calendar_show_background: true,
            widget_calendar_custom_bg_enabled: false,
            widget_calendar_custom_bg_color: [22, 24, 30, 224],
            widget_calendar_x: 48.0,
            widget_calendar_y: 286.0,
            widget_clock_custom_bg_enabled: false,
            widget_clock_custom_bg_color: [22, 24, 30, 224],
            widget_controls_enabled: false,
            widget_controls_layout: WidgetControlsLayout::ControlDeck,
            widget_controls_scale: 1.0,
            widget_controls_show_background: true,
            widget_controls_custom_bg_enabled: false,
            widget_controls_custom_bg_color: [22, 24, 30, 224],
            widget_controls_x: 320.0,
            widget_controls_y: 64.0,
            widget_lyric_enabled: false,
            widget_lyric_layout: WidgetLyricLayout::KaraokeStage,
            widget_lyric_text_align: WidgetTextAlign::Center,
            widget_lyric_scale: 1.0,
            widget_lyric_show_background: true,
            widget_lyric_custom_bg_enabled: false,
            widget_lyric_custom_bg_color: [22, 24, 30, 224],
            widget_lyric_x: 320.0,
            widget_lyric_y: 234.0,
            widget_visualizer_custom_bg_enabled: false,
            widget_visualizer_custom_bg_color: [22, 24, 30, 224],
            widget_stack_horizontal: false,
            widget_gap: 10.0,
            widget_color_source: WidgetColorSource::Settings,
            dock_enabled: false,
            dock_position: DockPosition::Bottom,
            dock_edge_margin: 6.0,
            dock_auto_hide: false,
            dock_auto_hide_delay_ms: 400,
            dock_icon_size: 36.0,
            dock_corner_radius: 20.0,
            dock_theme: DockTheme::Auto,
            dock_layout_style: DockLayoutStyle::MinimalDark,
            dock_color_mode: DockColorMode::Auto,
            dock_blur_enabled: true,
            dock_blur_strength: 0.78,
            dock_animation_enabled: true,
            dock_magnification: 1.28,
            dock_padding: 12.0,
            dock_item_margin: 7.0,
            dock_show_previews: true,
            dock_show_tray: true,
            dock_show_media: true,
            dock_launcher_icon: DockLauncherIcon::DefaultGrid,
            dock_all_apps_grouping: DockAllAppsGrouping::ByCategory,
            dock_popup_position: DockPopupPosition::AboveDock,
            dock_sync_windows_taskbar: true,
            dock_all_apps_layout: DockAllAppsLayout::MinimalBento,
            dock_color_source: WidgetColorSource::Settings,
            dock_pinned_apps: Vec::new(),
            clock_timezone: "Local".to_owned(),
            clock_24h: true,
            clock_show_seconds: false,
            bg_color: [20, 20, 22, 244],
            custom_card_bg_enabled: false,
            custom_card_bg_color: [30, 30, 34, 232],
            background_material: BackgroundMaterial::Solid,
            accent_color: [250, 250, 250],
            text_color: [250, 250, 250],
            theme_mode: ThemeMode::Dark,
            custom_themes: Vec::new(),
            border_alpha: 36,
            corner_radius: 22,
            font_name: String::new(),
            text_align: TextAlign::Left,
            discord_client_id: String::new(),
            discord_client_secret: String::new(),
            discord_redirect_uri: "http://127.0.0.1:17420/callback".to_owned(),
            discord_access_token: String::new(),
            discord_username: String::new(),
            discord_auto_link: true,
            show_discord_tab: true,
            google_oauth_client_id: String::new(),
            google_oauth_client_secret: String::new(),
            google_oauth_redirect_uri: String::new(),
            google_oauth_refresh_token: String::new(),
            google_oauth_email: String::new(),
            show_notifications: true,
            notification_sound: true,
            auto_update: true,
            show_lyrics: true,
            lyric_layout: LyricLayout::Default,
            lyrics_black_background: false,
            expanded_lyrics_album_background: false,
            lyrics_album_blur: 16,
            lyrics_album_dim: 48,
            pill_album_cover_color: false,
            dynamic_album_color: true,
            show_pill_translation: true,
            slider_shape: SliderShape::Pixel,
            karaoke_lyrics: true,
            karaoke_lyric_mode: KaraokeLyricMode::Original,
            karaoke_animation: KaraokeAnimation::Classic,
            lyric_line_transition: LyricLineTransition::SlideUp,
            lyric_source: LyricSource::Auto,
            romaji_lyrics: true,
            translate_lyrics: true,
            lyric_translate_lang: "id".to_owned(),
            lyric_offset_ms: 0,
            show_todo: true,
            show_calendar: true,
            show_pomodoro: true,
            show_battery: true,
            show_game_guide: false,
            start_with_os: false,
            reduced_motion: false,
            pomodoro_focus_mins: 25,
            pomodoro_short_break_mins: 5,
            pomodoro_long_break_mins: 15,
            google_calendar_ics_url: String::new(),
            taskbar_monitor_enabled: true,
            taskbar_show_cpu: true,
            taskbar_show_ram: true,
            taskbar_show_disk: false,
            taskbar_show_network: true,
            taskbar_show_battery: true,
            taskbar_format: TaskbarFormat::CompactText,
            taskbar_position: TaskbarPosition::LeftOfTray,
            taskbar_interval_ms: 1000,
            battery_low_alerts: true,
            battery_warn_pct: 20,
            battery_critical_pct: 10,
        }
    }
}

pub const TRANSLATE_LANGUAGES: &[(&str, &str)] = &[
    ("id", "Indonesian"),
    ("en", "English"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh-CN", "Chinese"),
    ("ar", "Arabic"),
    ("es", "Spanish"),
];

pub const COMMON_TIMEZONES: &[(&str, &str)] = &[
    ("Local", "System Local"),
    ("UTC", "UTC"),
    ("Asia/Jakarta", "WIB — Asia/Jakarta"),
    ("Asia/Makassar", "WITA — Asia/Makassar"),
    ("Asia/Jayapura", "WIT — Asia/Jayapura"),
    ("Asia/Singapore", "SGT — Asia/Singapore"),
    ("Asia/Tokyo", "JST — Asia/Tokyo"),
    ("Asia/Seoul", "KST — Asia/Seoul"),
    ("Europe/London", "GMT/BST — Europe/London"),
    ("Europe/Berlin", "CET — Europe/Berlin"),
    ("America/New_York", "EST/EDT — New York"),
    ("America/Los_Angeles", "PST/PDT — Los Angeles"),
    ("Australia/Sydney", "AEST — Sydney"),
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomTheme {
    pub name: String,
    #[serde(default)]
    pub mode: ThemeMode,
    pub bg_color: [u8; 4],
    pub accent_color: [u8; 3],
    pub text_color: [u8; 3],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum KaraokeAnimation {
    #[default]
    Classic,
    NeonPulse,
    Rainbow,
    Bounce,
    Wave,
    Shake,
    Fire,
    Ice,
    Gold,
    Ghost,
}

impl KaraokeAnimation {
    pub const ALL: [Self; 10] = [
        Self::Classic,
        Self::NeonPulse,
        Self::Rainbow,
        Self::Bounce,
        Self::Wave,
        Self::Shake,
        Self::Fire,
        Self::Ice,
        Self::Gold,
        Self::Ghost,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic Wipe",
            Self::NeonPulse => "Neon Pulse",
            Self::Rainbow => "Rainbow",
            Self::Bounce => "Bounce",
            Self::Wave => "Wave",
            Self::Shake => "Shake",
            Self::Fire => "Fire",
            Self::Ice => "Ice",
            Self::Gold => "Gold Sparkle",
            Self::Ghost => "Ghost Fade",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum LyricLineTransition {
    #[default]
    SlideUp,
    SlideDown,
    SlideLeft,
    SlideRight,
    CrossFade,
    ZoomIn,
    ZoomOut,
    BlurPop,
    FlipVertical,
    ElasticDrop,
    CascadeWave,
    TypeReveal,
    CenterSplit,
    TiltRise,
    Instant,
}

impl LyricLineTransition {
    pub const ALL: [Self; 15] = [
        Self::SlideUp,
        Self::SlideDown,
        Self::SlideLeft,
        Self::SlideRight,
        Self::CrossFade,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::BlurPop,
        Self::FlipVertical,
        Self::ElasticDrop,
        Self::CascadeWave,
        Self::TypeReveal,
        Self::CenterSplit,
        Self::TiltRise,
        Self::Instant,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SlideUp => "Slide Up",
            Self::SlideDown => "Slide Down",
            Self::SlideLeft => "Slide Left",
            Self::SlideRight => "Slide Right",
            Self::CrossFade => "Cross Fade",
            Self::ZoomIn => "Zoom In",
            Self::ZoomOut => "Zoom Out",
            Self::BlurPop => "Soft Pop",
            Self::FlipVertical => "Vertical Flip",
            Self::ElasticDrop => "Elastic Drop",
            Self::CascadeWave => "Cascade Wave",
            Self::TypeReveal => "Type Reveal",
            Self::CenterSplit => "Center Split",
            Self::TiltRise => "Tilt Rise",
            Self::Instant => "Instant Cut",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub enum LyricSource {
    #[default]
    Auto,
    BetterLyrics,
    Unison,
    BiniLyrics,
    LrcLib,
    QQMusic,
}

impl LyricSource {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::BetterLyrics,
        Self::Unison,
        Self::BiniLyrics,
        Self::LrcLib,
        Self::QQMusic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Word-Sync First)",
            Self::BetterLyrics => "Better Lyrics",
            Self::Unison => "Unison",
            Self::BiniLyrics => "BiniLyrics (lrc.red)",
            Self::LrcLib => "LRCLIB",
            Self::QQMusic => "QQMusic",
        }
    }

    /// Ordered provider fallback chain: tries the selected source first, then automatically
    /// falls back across every remaining provider (Windows & Linux).
    pub fn fallback_chain(self) -> [Self; 5] {
        match self {
            Self::Auto | Self::BetterLyrics => [
                Self::BetterLyrics,
                Self::BiniLyrics,
                Self::Unison,
                Self::LrcLib,
                Self::QQMusic,
            ],
            Self::Unison => [
                Self::Unison,
                Self::BetterLyrics,
                Self::BiniLyrics,
                Self::LrcLib,
                Self::QQMusic,
            ],
            Self::BiniLyrics => [
                Self::BiniLyrics,
                Self::BetterLyrics,
                Self::Unison,
                Self::LrcLib,
                Self::QQMusic,
            ],
            Self::LrcLib => [
                Self::LrcLib,
                Self::BetterLyrics,
                Self::BiniLyrics,
                Self::Unison,
                Self::QQMusic,
            ],
            Self::QQMusic => [
                Self::QQMusic,
                Self::LrcLib,
                Self::BetterLyrics,
                Self::BiniLyrics,
                Self::Unison,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeSurfaceStyle {
    MinimalDark,
    MinimalLight,
    Flat,
    Glassmorphism,
    Claymorphism,
    NeoBrutalism,
    Neumorphism,
    Cozy,
    AnimeGlow,
    CyberGlow,
    ElevatedDark,
    ElevatedLight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCollection {
    Assets,
    Liebert,
}

impl ThemeCollection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Assets => "Asset Themes",
            Self::Liebert => "Liebert",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub collection: ThemeCollection,
    pub mode: ThemeMode,
    pub bg_color: [u8; 4],
    pub accent_color: [u8; 3],
    pub text_color: [u8; 3],
    pub border_alpha: u8,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    // --- Asset Themes (extracted from assets/theme/*) ---
    ThemePreset {
        id: "minimalism_dark",
        name: "Minimalism Dark",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [20, 20, 22, 244],
        accent_color: [250, 250, 250],
        text_color: [250, 250, 250],
        border_alpha: 36,
    },
    ThemePreset {
        id: "minimalism",
        name: "Minimalism",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Light,
        bg_color: [255, 255, 255, 248],
        accent_color: [17, 17, 17],
        text_color: [17, 17, 17],
        border_alpha: 28,
    },
    ThemePreset {
        id: "flat",
        name: "Flat",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [30, 41, 59, 244],
        accent_color: [56, 189, 248],
        text_color: [248, 250, 252],
        border_alpha: 32,
    },
    ThemePreset {
        id: "glassmorphism",
        name: "Glassmorphism",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [30, 27, 75, 212],
        accent_color: [103, 232, 249],
        text_color: [255, 255, 255],
        border_alpha: 58,
    },
    ThemePreset {
        id: "claymorphism",
        name: "Claymorphism",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Light,
        bg_color: [247, 245, 255, 248],
        accent_color: [124, 93, 250],
        text_color: [45, 38, 75],
        border_alpha: 42,
    },
    ThemePreset {
        id: "neo_brutalism",
        name: "Neo Brutalism",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Light,
        bg_color: [255, 229, 0, 250],
        accent_color: [255, 90, 95],
        text_color: [0, 0, 0],
        border_alpha: 180,
    },
    ThemePreset {
        id: "neumorphism",
        name: "Neumorphism",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Light,
        bg_color: [224, 229, 236, 248],
        accent_color: [79, 70, 229],
        text_color: [45, 55, 72],
        border_alpha: 38,
    },
    ThemePreset {
        id: "cozy",
        name: "Cozy",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Light,
        bg_color: [250, 244, 235, 248],
        accent_color: [217, 119, 87],
        text_color: [61, 47, 40],
        border_alpha: 30,
    },
    ThemePreset {
        id: "anime",
        name: "Anime",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [26, 19, 40, 244],
        accent_color: [255, 92, 141],
        text_color: [255, 245, 250],
        border_alpha: 44,
    },
    ThemePreset {
        id: "cyberpunk_2077_theme",
        name: "Cyberpunk 2077 (Asset)",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [11, 12, 18, 246],
        accent_color: [252, 238, 10],
        text_color: [244, 246, 255],
        border_alpha: 42,
    },
    ThemePreset {
        id: "macos_style",
        name: "macOS Style",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [20, 20, 24, 236],
        accent_color: [10, 132, 255],
        text_color: [244, 244, 245],
        border_alpha: 40,
    },
    ThemePreset {
        id: "windows_11_fluent",
        name: "Windows 11 Fluent",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [32, 32, 32, 238],
        accent_color: [96, 205, 255],
        text_color: [255, 255, 255],
        border_alpha: 44,
    },
    ThemePreset {
        id: "google_material_3",
        name: "Google Material 3",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [20, 18, 24, 246],
        accent_color: [208, 188, 255],
        text_color: [230, 224, 233],
        border_alpha: 38,
    },
    ThemePreset {
        id: "hyprland_caelestia",
        name: "Hyprland Caelestia",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [22, 19, 29, 244],
        accent_color: [203, 166, 247],
        text_color: [234, 228, 247],
        border_alpha: 42,
    },
    ThemePreset {
        id: "hyprland_end_4",
        name: "Hyprland end-4",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [17, 19, 24, 244],
        accent_color: [186, 200, 255],
        text_color: [226, 226, 233],
        border_alpha: 40,
    },
    ThemePreset {
        id: "hyprland_noctalia",
        name: "Hyprland Noctalia",
        collection: ThemeCollection::Assets,
        mode: ThemeMode::Dark,
        bg_color: [13, 15, 20, 246],
        accent_color: [122, 162, 247],
        text_color: [192, 202, 245],
        border_alpha: 38,
    },
    // --- Liebert (previous built-in theme collection) ---
    ThemePreset {
        id: "obsidian",
        name: "Obsidian",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [16, 16, 20, 240],
        accent_color: [110, 195, 255],
        text_color: [245, 245, 248],
        border_alpha: 36,
    },
    ThemePreset {
        id: "crimson",
        name: "Crimson",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [30, 29, 28, 248],
        accent_color: [224, 92, 98],
        text_color: [248, 246, 245],
        border_alpha: 28,
    },
    ThemePreset {
        id: "midnight",
        name: "Midnight",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [15, 23, 42, 235],
        accent_color: [96, 165, 250],
        text_color: [241, 245, 249],
        border_alpha: 48,
    },
    ThemePreset {
        id: "amoled",
        name: "AMOLED",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [0, 0, 0, 252],
        accent_color: [52, 211, 153],
        text_color: [255, 255, 255],
        border_alpha: 28,
    },
    ThemePreset {
        id: "slate",
        name: "Slate",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [36, 40, 48, 236],
        accent_color: [244, 162, 97],
        text_color: [248, 250, 252],
        border_alpha: 52,
    },
    ThemePreset {
        id: "aurora",
        name: "Aurora Emerald",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [10, 24, 22, 238],
        accent_color: [45, 212, 191],
        text_color: [236, 253, 245],
        border_alpha: 42,
    },
    ThemePreset {
        id: "sakura",
        name: "Sakura Dusk",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [26, 16, 24, 240],
        accent_color: [244, 114, 182],
        text_color: [253, 242, 248],
        border_alpha: 40,
    },
    ThemePreset {
        id: "cyberpunk",
        name: "Cyberpunk Neon",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [14, 12, 28, 242],
        accent_color: [192, 132, 252],
        text_color: [245, 243, 255],
        border_alpha: 46,
    },
    ThemePreset {
        id: "nord",
        name: "Nordic Frost",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [34, 40, 50, 238],
        accent_color: [136, 192, 208],
        text_color: [236, 239, 244],
        border_alpha: 44,
    },
    ThemePreset {
        id: "sunset",
        name: "Sunset Amber",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [28, 18, 16, 242],
        accent_color: [251, 146, 60],
        text_color: [255, 247, 237],
        border_alpha: 38,
    },
    ThemePreset {
        id: "lavender",
        name: "Lavender Mist",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [22, 20, 34, 238],
        accent_color: [165, 180, 252],
        text_color: [238, 242, 255],
        border_alpha: 44,
    },
    ThemePreset {
        id: "matcha",
        name: "Matcha Zen",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [18, 24, 18, 240],
        accent_color: [134, 205, 120],
        text_color: [242, 248, 240],
        border_alpha: 36,
    },
    ThemePreset {
        id: "cyberpunk2077",
        name: "Cyberpunk 2077",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [12, 10, 6, 244],
        accent_color: [252, 238, 33],
        text_color: [250, 250, 240],
        border_alpha: 30,
    },
    ThemePreset {
        id: "witcher",
        name: "Witcher Steel",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [24, 20, 16, 242],
        accent_color: [193, 154, 107],
        text_color: [240, 232, 216],
        border_alpha: 32,
    },
    ThemePreset {
        id: "zelda",
        name: "Zelda Hyrule",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [18, 32, 26, 240],
        accent_color: [212, 175, 55],
        text_color: [235, 248, 240],
        border_alpha: 36,
    },
    ThemePreset {
        id: "genshin",
        name: "Genshin Gold",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [34, 28, 24, 242],
        accent_color: [236, 196, 120],
        text_color: [250, 242, 224],
        border_alpha: 34,
    },
    ThemePreset {
        id: "valorant",
        name: "Valorant Red",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [16, 18, 24, 242],
        accent_color: [255, 70, 85],
        text_color: [245, 245, 250],
        border_alpha: 36,
    },
    ThemePreset {
        id: "minecraft",
        name: "Minecraft Grass",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [30, 42, 30, 242],
        accent_color: [126, 200, 80],
        text_color: [235, 245, 225],
        border_alpha: 32,
    },
    ThemePreset {
        id: "godofwar",
        name: "God of War",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [26, 18, 14, 244],
        accent_color: [190, 60, 45],
        text_color: [245, 235, 225],
        border_alpha: 30,
    },
    ThemePreset {
        id: "hades",
        name: "Hades Inferno",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [20, 10, 14, 244],
        accent_color: [240, 80, 60],
        text_color: [255, 235, 225],
        border_alpha: 30,
    },
    ThemePreset {
        id: "eldenring",
        name: "Elden Ring",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [22, 20, 14, 244],
        accent_color: [214, 178, 94],
        text_color: [245, 238, 210],
        border_alpha: 32,
    },
    ThemePreset {
        id: "persona5",
        name: "Persona 5",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [18, 18, 22, 246],
        accent_color: [230, 30, 40],
        text_color: [250, 250, 252],
        border_alpha: 28,
    },
    ThemePreset {
        id: "stardew",
        name: "Stardew Valley",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [40, 30, 22, 242],
        accent_color: [240, 170, 70],
        text_color: [250, 235, 200],
        border_alpha: 34,
    },
    ThemePreset {
        id: "mintchoco",
        name: "Mint Choco",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [30, 40, 36, 240],
        accent_color: [130, 220, 180],
        text_color: [235, 250, 240],
        border_alpha: 34,
    },
    ThemePreset {
        id: "oceandeep",
        name: "Ocean Deep",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [10, 30, 50, 240],
        accent_color: [64, 180, 220],
        text_color: [230, 245, 255],
        border_alpha: 38,
    },
    ThemePreset {
        id: "berry",
        name: "Berry Punch",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [32, 16, 30, 242],
        accent_color: [230, 90, 150],
        text_color: [250, 230, 240],
        border_alpha: 34,
    },
    ThemePreset {
        id: "coffee",
        name: "Coffee Roast",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [36, 28, 22, 244],
        accent_color: [190, 140, 90],
        text_color: [245, 235, 220],
        border_alpha: 32,
    },
    ThemePreset {
        id: "forest",
        name: "Forest Canopy",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [20, 36, 26, 242],
        accent_color: [90, 180, 110],
        text_color: [230, 245, 235],
        border_alpha: 34,
    },
    ThemePreset {
        id: "paperlight",
        name: "Paper Light",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [245, 244, 240, 245],
        accent_color: [37, 99, 235],
        text_color: [30, 32, 36],
        border_alpha: 20,
    },
    ThemePreset {
        id: "cloudlight",
        name: "Cloud Light",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [235, 240, 247, 242],
        accent_color: [64, 120, 220],
        text_color: [28, 32, 40],
        border_alpha: 20,
    },
    ThemePreset {
        id: "creamlight",
        name: "Cream Light",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [250, 245, 235, 245],
        accent_color: [200, 120, 60],
        text_color: [50, 40, 30],
        border_alpha: 20,
    },
    ThemePreset {
        id: "mintlight",
        name: "Mint Light",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [232, 248, 240, 242],
        accent_color: [30, 160, 120],
        text_color: [30, 55, 45],
        border_alpha: 20,
    },
    ThemePreset {
        id: "peachlight",
        name: "Peach Light",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [255, 240, 235, 245],
        accent_color: [255, 140, 120],
        text_color: [70, 45, 40],
        border_alpha: 20,
    },
    ThemePreset {
        id: "coralreef",
        name: "Coral Reef",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [255, 246, 240, 245],
        accent_color: [255, 110, 90],
        text_color: [60, 40, 40],
        border_alpha: 20,
    },
    ThemePreset {
        id: "lemonlight",
        name: "Lemon Zest",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [250, 250, 230, 245],
        accent_color: [220, 190, 40],
        text_color: [50, 50, 35],
        border_alpha: 20,
    },
    ThemePreset {
        id: "animalcrossing",
        name: "Animal Crossing",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [235, 248, 235, 242],
        accent_color: [90, 190, 120],
        text_color: [40, 60, 45],
        border_alpha: 20,
    },
    ThemePreset {
        id: "pokemon",
        name: "Pokemon Yellow",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [250, 244, 220, 245],
        accent_color: [235, 70, 50],
        text_color: [40, 35, 30],
        border_alpha: 20,
    },
    ThemePreset {
        id: "hollowknight",
        name: "Hollow Knight",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [17, 22, 34, 244],
        accent_color: [168, 212, 240],
        text_color: [235, 242, 250],
        border_alpha: 0,
    },
    ThemePreset {
        id: "portal_light",
        name: "Portal Aperture",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [242, 246, 250, 246],
        accent_color: [255, 132, 24],
        text_color: [26, 36, 48],
        border_alpha: 0,
    },
    ThemePreset {
        id: "doom_eternal",
        name: "Doom Argent",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [20, 12, 12, 244],
        accent_color: [236, 62, 42],
        text_color: [248, 226, 214],
        border_alpha: 0,
    },
    ThemePreset {
        id: "splatoon_light",
        name: "Splatoon Ink",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [247, 245, 255, 246],
        accent_color: [118, 66, 245],
        text_color: [34, 24, 58],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_sage_cream",
        name: "ColorHunt Sage",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [241, 240, 232, 246],
        accent_color: [120, 148, 122],
        text_color: [48, 56, 48],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_retro_latte",
        name: "ColorHunt Latte",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [248, 237, 227, 246],
        accent_color: [197, 112, 93],
        text_color: [66, 48, 42],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_pastel_lilac",
        name: "ColorHunt Lilac",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [244, 238, 255, 246],
        accent_color: [166, 177, 225],
        text_color: [66, 72, 116],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_teal_gold",
        name: "ColorHunt Deep Teal",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [24, 61, 61, 242],
        accent_color: [147, 177, 166],
        text_color: [238, 245, 240],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_terracotta",
        name: "ColorHunt Terracotta",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [44, 51, 51, 242],
        accent_color: [226, 112, 60],
        text_color: [231, 246, 242],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_navy_mint",
        name: "ColorHunt Navy Mint",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Dark,
        bg_color: [27, 38, 44, 244],
        accent_color: [50, 130, 184],
        text_color: [187, 225, 250],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_blush_sky",
        name: "ColorHunt Blush Sky",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [255, 242, 242, 246],
        accent_color: [120, 134, 199],
        text_color: [45, 51, 107],
        border_alpha: 0,
    },
    ThemePreset {
        id: "ch_matcha_cream",
        name: "ColorHunt Matcha Cream",
        collection: ThemeCollection::Liebert,
        mode: ThemeMode::Light,
        bg_color: [246, 244, 235, 246],
        accent_color: [116, 155, 194],
        text_color: [50, 74, 96],
        border_alpha: 0,
    },
];

impl Config {
    pub fn path() -> Option<PathBuf> {
        ProjectDirs::from("", "", "liebert-dynamic-island")
            .map(|dirs| dirs.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::from_toml_str(&raw)
    }

    pub fn from_toml_str(raw: &str) -> Self {
        let mut cfg: Self = toml::from_str(raw).unwrap_or_default();
        // The old combined toggle enabled both effects; keep that meaning for existing configs.
        if !raw.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("pill_album_cover_color") && line.contains('=')
        }) {
            cfg.pill_album_cover_color = cfg.expanded_lyrics_album_background;
        }
        cfg.scale = cfg.scale.clamp(0.75, 1.5);
        cfg.idle_width = cfg.idle_width.clamp(110.0, 240.0);
        cfg.expanded_width = cfg.expanded_width.clamp(320.0, 520.0);
        cfg.top_offset_px = cfg.top_offset_px.clamp(0.0, 60.0);
        cfg.collapse_timeout_secs = cfg.collapse_timeout_secs.clamp(2, 15);
        cfg.hover_delay_ms = cfg.hover_delay_ms.min(3000);
        cfg.tab_switch_delay_ms = cfg.tab_switch_delay_ms.min(600);
        cfg.auto_hide_delay_secs = cfg.auto_hide_delay_secs.clamp(0, 60);
        cfg.corner_radius = cfg.corner_radius.clamp(8, 28);
        cfg.lyrics_album_blur = cfg.lyrics_album_blur.min(40);
        cfg.lyrics_album_dim = cfg.lyrics_album_dim.min(85);
        cfg.fullscreen_excluded_apps = cfg
            .fullscreen_excluded_apps
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        cfg.lyric_offset_ms = cfg.lyric_offset_ms.clamp(-5000, 5000);
        cfg.pomodoro_focus_mins = cfg.pomodoro_focus_mins.clamp(1, 120);
        cfg.pomodoro_short_break_mins = cfg.pomodoro_short_break_mins.clamp(1, 60);
        cfg.pomodoro_long_break_mins = cfg.pomodoro_long_break_mins.clamp(1, 90);
        cfg.taskbar_interval_ms = cfg.taskbar_interval_ms.clamp(500, 5000);
        cfg.battery_warn_pct = cfg.battery_warn_pct.clamp(5, 50);
        cfg.battery_critical_pct = cfg
            .battery_critical_pct
            .clamp(3, 30)
            .min(cfg.battery_warn_pct);
        cfg.desktop_clock_scale = cfg.desktop_clock_scale.clamp(0.7, 1.8);
        cfg.desktop_clock_x = cfg.desktop_clock_x.clamp(0.0, 10000.0);
        cfg.desktop_clock_y = cfg.desktop_clock_y.clamp(0.0, 10000.0);
        cfg.widget_visualizer_x = cfg.widget_visualizer_x.clamp(0.0, 10000.0);
        cfg.widget_visualizer_y = cfg.widget_visualizer_y.clamp(0.0, 10000.0);
        cfg.widget_calendar_x = cfg.widget_calendar_x.clamp(0.0, 10000.0);
        cfg.widget_calendar_y = cfg.widget_calendar_y.clamp(0.0, 10000.0);
        cfg.widget_controls_x = cfg.widget_controls_x.clamp(0.0, 10000.0);
        cfg.widget_controls_y = cfg.widget_controls_y.clamp(0.0, 10000.0);
        cfg.widget_lyric_x = cfg.widget_lyric_x.clamp(0.0, 10000.0);
        cfg.widget_lyric_y = cfg.widget_lyric_y.clamp(0.0, 10000.0);
        cfg.widget_blur_strength = cfg.widget_blur_strength.clamp(0.0, 1.0);
        cfg.widget_gap = cfg.widget_gap.clamp(4.0, 24.0);
        cfg.dock_icon_size = cfg.dock_icon_size.clamp(26.0, 52.0);
        cfg.dock_auto_hide_delay_ms = cfg.dock_auto_hide_delay_ms.clamp(0, 3000);
        cfg.dock_corner_radius = cfg.dock_corner_radius.clamp(6.0, 28.0);
        cfg.dock_blur_strength = cfg.dock_blur_strength.clamp(0.0, 1.0);
        cfg.dock_magnification = cfg.dock_magnification.clamp(1.0, 1.5);
        cfg.dock_padding = cfg.dock_padding.clamp(6.0, 24.0);
        cfg.dock_item_margin = cfg.dock_item_margin.clamp(2.0, 18.0);
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        fs::write(path, encoded)
    }

    /// Saves config while preserving live widget coordinates on disk (used by the Settings
    /// process so changing widget appearance never overwrites dragged desktop positions).
    pub fn save_preserving_widget_positions(&mut self) -> std::io::Result<()> {
        if Self::path().is_some_and(|p| p.is_file()) {
            let disk = Self::load();
            self.desktop_clock_x = disk.desktop_clock_x;
            self.desktop_clock_y = disk.desktop_clock_y;
            self.widget_visualizer_x = disk.widget_visualizer_x;
            self.widget_visualizer_y = disk.widget_visualizer_y;
            self.widget_calendar_x = disk.widget_calendar_x;
            self.widget_calendar_y = disk.widget_calendar_y;
            self.widget_controls_x = disk.widget_controls_x;
            self.widget_controls_y = disk.widget_controls_y;
            self.widget_lyric_x = disk.widget_lyric_x;
            self.widget_lyric_y = disk.widget_lyric_y;
        }
        self.save()
    }

    pub fn any_desktop_widget_enabled(&self) -> bool {
        self.desktop_clock_enabled
            || self.widget_visualizer_enabled
            || self.widget_calendar_enabled
            || self.widget_controls_enabled
            || self.widget_lyric_enabled
    }

    pub fn matching_preset(&self) -> Option<&'static ThemePreset> {
        THEME_PRESETS.iter().find(|p| {
            p.bg_color == self.bg_color
                && p.accent_color == self.accent_color
                && p.text_color == self.text_color
        })
    }

    /// Resolves the active theme's visual surface style (box-shadow, border, depth, bevel, glow)
    /// so `SoftCanvas` / `src/ui/` renders every theme distinctly per `assets/theme/RULES.md`.
    pub fn surface_style(&self) -> ThemeSurfaceStyle {
        match self.matching_preset().map(|p| p.id) {
            Some("minimalism_dark") => ThemeSurfaceStyle::MinimalDark,
            Some("minimalism") => ThemeSurfaceStyle::MinimalLight,
            Some("flat") => ThemeSurfaceStyle::Flat,
            Some("glassmorphism") => ThemeSurfaceStyle::Glassmorphism,
            Some("claymorphism") => ThemeSurfaceStyle::Claymorphism,
            Some("neo_brutalism") => ThemeSurfaceStyle::NeoBrutalism,
            Some("neumorphism") => ThemeSurfaceStyle::Neumorphism,
            Some("cozy") => ThemeSurfaceStyle::Cozy,
            Some("anime") => ThemeSurfaceStyle::AnimeGlow,
            Some("cyberpunk_2077_theme") => ThemeSurfaceStyle::CyberGlow,
            _ if self.theme_mode == ThemeMode::Light => ThemeSurfaceStyle::ElevatedLight,
            _ => ThemeSurfaceStyle::ElevatedDark,
        }
    }

    /// Resolves the signature corner radius from `assets/theme/RULES.md` for the active preset.
    pub fn style_radius_u8(&self) -> u8 {
        match self.matching_preset().map(|p| p.id) {
            Some("minimalism_dark") => 24,
            Some("windows_11_fluent") => 12,
            Some("hyprland_noctalia") => 14,
            Some("google_material_3" | "hyprland_caelestia") => 20,
            Some(_) => 18,
            None => self.corner_radius.clamp(8, 28),
        }
    }

    pub fn apply_preset(&mut self, name: &str) {
        if let Some(preset) = THEME_PRESETS.iter().find(|p| p.id == name) {
            self.bg_color = preset.bg_color;
            self.accent_color = preset.accent_color;
            self.text_color = preset.text_color;
            self.theme_mode = preset.mode;
            self.border_alpha = preset.border_alpha;
            // Keep widgets and dock synchronized with the selected theme's palette.
            self.widget_theme = WidgetTheme::Auto;
            self.dock_theme = DockTheme::Auto;
        }
    }

    pub fn apply_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        if let Some(preset) = THEME_PRESETS.iter().find(|p| p.mode == mode) {
            self.apply_preset(preset.id);
        }
    }

    pub fn save_custom_theme(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let theme = CustomTheme {
            name: name.to_owned(),
            mode: self.theme_mode,
            bg_color: self.bg_color,
            accent_color: self.accent_color,
            text_color: self.text_color,
        };
        if let Some(slot) = self.custom_themes.iter_mut().find(|t| t.name == name) {
            *slot = theme;
        } else {
            self.custom_themes.push(theme);
        }
    }

    pub fn apply_custom_theme(&mut self, idx: usize) {
        if let Some(theme) = self.custom_themes.get(idx).cloned() {
            self.bg_color = theme.bg_color;
            self.accent_color = theme.accent_color;
            self.text_color = theme.text_color;
            self.theme_mode = theme.mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_layout_styles_offer_twenty_distinct_choices() {
        assert_eq!(DockLayoutStyle::ALL.len(), 21);
        assert_eq!(DockLayoutStyle::default(), DockLayoutStyle::MinimalDark);
        assert_eq!(DockAllAppsLayout::default(), DockAllAppsLayout::MinimalBento);
        let mut labels = DockLayoutStyle::ALL
            .into_iter()
            .map(DockLayoutStyle::label)
            .collect::<Vec<_>>();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 21);
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = Config::default();
        assert!(!cfg.auto_hide_when_idle);
        assert_eq!(cfg.scale, 1.0);
        assert_eq!(cfg.top_offset_px, 10.0);
        assert!(cfg.notch_dock_mode);
        assert_eq!(cfg.collapse_timeout_secs, 5);
        assert_eq!(cfg.auto_hide_delay_secs, 5);
        assert!(cfg.hide_in_fullscreen);
        assert!(!cfg.fullscreen_peek);
        assert_eq!(cfg.idle_display, IdleDisplayMode::Auto);
        assert!(cfg.show_idle_mascot);
        assert_eq!(cfg.idle_mascot_gap, 7.0);
        assert_eq!(cfg.idle_custom_text, "Liebert");
        assert_eq!(cfg.idle_custom_icon, IdlePillIcon::Spark);
        assert_eq!(cfg.idle_custom_modules.len(), 4);
        assert!(!cfg.desktop_clock_enabled);
        assert_eq!(cfg.desktop_clock_layout, DesktopClockLayout::Minimal);
        assert!(!cfg.dock_enabled);
        assert!(cfg.dock_pinned_apps.is_empty());
        assert!(!cfg.swap_pill_mascot_cover);
        assert_eq!(IdleDisplayMode::ALL.len(), 10);
        assert_eq!(IdlePillIcon::ALL.len(), 18);
        assert_eq!(cfg.background_material, BackgroundMaterial::Solid);
        assert_eq!(cfg.clock_timezone, "Local");
        assert!(cfg.show_notifications && cfg.show_lyrics && cfg.show_todo && cfg.show_calendar);
        assert!(!cfg.show_game_guide);
        assert!(cfg.notification_sound && cfg.auto_update);
        assert_eq!(cfg.hover_delay_ms, 200);
        assert_eq!(cfg.tab_switch_delay_ms, 120);
        assert!(cfg.dynamic_album_color && cfg.show_pill_translation);
        assert!(
            !cfg.auto_width && !cfg.expanded_lyrics_album_background && !cfg.pill_album_cover_color
        );
        assert_eq!(cfg.lyrics_album_blur, 16);
        assert_eq!(cfg.lyrics_album_dim, 48);
        assert_eq!(LyricLayout::ALL.len(), 8);
        assert_eq!(cfg.lyric_layout, LyricLayout::Default);
        assert!(!cfg.lyrics_black_background);
        assert!(cfg.system_pill_show_fps_in_games);
        assert!(!cfg.fullscreen_keep_visible_in_games);
        assert!(cfg.fullscreen_excluded_apps.is_empty());
        assert!(cfg.discord_auto_link);
        assert_eq!(cfg.discord_redirect_uri, "http://127.0.0.1:17420/callback");
        assert!(cfg.google_oauth_redirect_uri.is_empty());
        assert_eq!(cfg.slider_shape, SliderShape::Pixel);
        assert_eq!(SliderShape::ALL.len(), 16);
        assert!(cfg.karaoke_lyrics && cfg.romaji_lyrics && cfg.translate_lyrics);
        assert_eq!(cfg.karaoke_lyric_mode, KaraokeLyricMode::Original);
        assert_eq!(cfg.text_align, TextAlign::Left);
        assert_eq!(cfg.lyric_translate_lang, "id");
        assert_eq!(cfg.lyric_offset_ms, 0);
        assert_eq!(cfg.widget_lyric_text_align, WidgetTextAlign::Center);
        assert_eq!(cfg.dock_color_source, WidgetColorSource::Settings);
        assert_eq!(DockAllAppsLayout::ALL.len(), 4);
    }

    #[test]
    fn widget_text_align_has_three_modes() {
        assert_eq!(WidgetTextAlign::ALL.len(), 3);
        assert_eq!(WidgetTextAlign::Left.label(), "Left");
        assert_eq!(WidgetTextAlign::Center.label(), "Center");
        assert_eq!(WidgetTextAlign::Right.label(), "Right");
    }

    #[test]
    fn toml_round_trip() {
        let mut cfg = Config {
            auto_hide_when_idle: true,
            auto_hide_delay_secs: 12,
            hide_in_fullscreen: true,
            hide_in_windowed_fullscreen: true,
            show_notifications: false,
            auto_width: true,
            expanded_lyrics_album_background: true,
            pill_album_cover_color: false,
            show_pill_translation: false,
            karaoke_lyrics: false,
            karaoke_lyric_mode: KaraokeLyricMode::Romaji,
            text_align: TextAlign::Right,
            romaji_lyrics: false,
            translate_lyrics: true,
            lyric_translate_lang: "en".to_owned(),
            lyric_offset_ms: -450,
            idle_display: IdleDisplayMode::Mascot,
            show_idle_mascot: false,
            idle_mascot_gap: 11.5,
            swap_pill_mascot_cover: true,
            idle_custom_text: "Focus".to_owned(),
            idle_custom_icon: IdlePillIcon::Bolt,
            background_material: BackgroundMaterial::Glassmorphism,
            clock_timezone: "Asia/Jakarta".to_owned(),
            clock_24h: false,
            clock_show_seconds: true,
            top_offset_px: 14.5,
            notch_dock_mode: false,
            collapse_timeout_secs: 8,
            hover_delay_ms: 450,
            tab_switch_delay_ms: 180,
            notification_sound: false,
            auto_update: false,
            google_calendar_ics_url: "https://calendar.google.com/calendar/ical/test/basic.ics"
                .to_owned(),
            ..Config::default()
        };
        cfg.apply_preset("amoled");
        let raw = toml::to_string_pretty(&cfg).expect("serialize config");
        let parsed = Config::from_toml_str(&raw);
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn legacy_partial_toml_loads_with_new_defaults() {
        let legacy =
            "auto_hide_when_idle = true\ntop_offset_px = 18.0\ncollapse_timeout_secs = 7\n";
        let parsed = Config::from_toml_str(legacy);
        assert!(parsed.auto_hide_when_idle);
        assert_eq!(parsed.top_offset_px, 18.0);
        assert_eq!(parsed.collapse_timeout_secs, 7);
        assert_eq!(parsed.scale, 1.0);
        assert!(parsed.show_idle_mascot);
        assert_eq!(parsed.idle_mascot_gap, 7.0);
        assert_eq!(parsed.idle_custom_text, "Liebert");
        assert_eq!(parsed.idle_custom_icon, IdlePillIcon::Spark);
        assert_eq!(parsed.background_material, BackgroundMaterial::Solid);
        assert_eq!(parsed.text_align, TextAlign::Left);
        assert_eq!(parsed.bg_color, Config::default().bg_color);
    }

    #[test]
    fn album_cover_toggles_migrate_independently() {
        let legacy = "expanded_lyrics_album_background = true\n";
        let parsed = Config::from_toml_str(legacy);
        assert!(parsed.expanded_lyrics_album_background && parsed.pill_album_cover_color);

        let split = "expanded_lyrics_album_background = true\npill_album_cover_color = false\n";
        let parsed = Config::from_toml_str(split);
        assert!(parsed.expanded_lyrics_album_background);
        assert!(!parsed.pill_album_cover_color);
    }

    #[test]
    fn invalid_toml_falls_back_to_default() {
        let parsed = Config::from_toml_str("not valid = [toml");
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn theme_presets_apply_and_match_round_trip() {
        assert!(THEME_PRESETS.len() >= 16);
        let mut cfg = Config::default();
        assert_eq!(cfg.matching_preset().map(|p| p.id), Some("minimalism_dark"));
        assert_eq!(cfg.widget_theme, WidgetTheme::Auto);
        assert_eq!(cfg.dock_theme, DockTheme::Auto);
        let assets_count = THEME_PRESETS
            .iter()
            .filter(|p| p.collection == ThemeCollection::Assets)
            .count();
        let liebert_count = THEME_PRESETS
            .iter()
            .filter(|p| p.collection == ThemeCollection::Liebert)
            .count();
        assert_eq!(assets_count, 16);
        assert!(liebert_count >= 40);
        for preset in THEME_PRESETS {
            cfg.apply_preset(preset.id);
            assert_eq!(cfg.matching_preset().map(|p| p.id), Some(preset.id));
            assert_eq!(cfg.widget_theme, WidgetTheme::Auto);
            assert_eq!(cfg.dock_theme, DockTheme::Auto);
        }
        cfg.accent_color = [12, 34, 56];
        assert!(cfg.matching_preset().is_none());
    }

    #[test]
    fn lyric_source_fallback_contains_all_providers() {
        assert_eq!(LyricSource::default(), LyricSource::Auto);
        for src in LyricSource::ALL {
            let chain = src.fallback_chain();
            assert_eq!(chain.len(), 5);
            if src != LyricSource::Auto {
                assert_eq!(chain[0], src);
            }
            for provider in [
                LyricSource::BetterLyrics,
                LyricSource::Unison,
                LyricSource::BiniLyrics,
                LyricSource::LrcLib,
                LyricSource::QQMusic,
            ] {
                assert!(chain.contains(&provider));
            }
        }
        let cfg = Config {
            lyric_source: LyricSource::QQMusic,
            ..Config::default()
        };
        let raw = toml::to_string_pretty(&cfg).expect("serialize lyric source");
        assert_eq!(Config::from_toml_str(&raw).lyric_source, LyricSource::QQMusic);
    }

    #[test]
    fn custom_themes_and_karaoke_animations_persist_round_trip() {
        assert_eq!(KaraokeAnimation::ALL.len(), 10);
        let mut cfg = Config {
            theme_mode: ThemeMode::Light,
            bg_color: [240, 236, 228, 245],
            accent_color: [190, 90, 60],
            text_color: [42, 36, 32],
            karaoke_animation: KaraokeAnimation::Rainbow,
            ..Config::default()
        };
        cfg.save_custom_theme("Warm Paper");
        assert_eq!(cfg.custom_themes.len(), 1);
        assert_eq!(cfg.custom_themes[0].mode, ThemeMode::Light);

        cfg.apply_preset("obsidian");
        assert_eq!(cfg.theme_mode, ThemeMode::Dark);
        cfg.apply_custom_theme(0);
        assert_eq!(cfg.theme_mode, ThemeMode::Light);
        assert_eq!(cfg.bg_color, [240, 236, 228, 245]);

        let raw = toml::to_string_pretty(&cfg).expect("serialize custom theme");
        let parsed = Config::from_toml_str(&raw);
        assert_eq!(parsed.custom_themes, cfg.custom_themes);
        assert_eq!(parsed.karaoke_animation, KaraokeAnimation::Rainbow);
    }

    #[test]
    fn dock_color_source_and_all_apps_layouts_persist_round_trip() {
        assert_eq!(DockAllAppsLayout::ALL.len(), 4);
        assert_eq!(WidgetColorSource::ALL.len(), 3);
        let mut cfg = Config {
            dock_color_source: WidgetColorSource::Wallpaper,
            dock_all_apps_layout: DockAllAppsLayout::MinimalBento,
            ..Config::default()
        };
        let raw = toml::to_string_pretty(&cfg).expect("serialize dock prefs");
        let parsed = Config::from_toml_str(&raw);
        assert_eq!(parsed.dock_color_source, WidgetColorSource::Wallpaper);
        assert_eq!(parsed.dock_all_apps_layout, DockAllAppsLayout::MinimalBento);
        cfg.dock_all_apps_layout = DockAllAppsLayout::CompactGrid;
        let parsed2 = Config::from_toml_str(&toml::to_string_pretty(&cfg).unwrap());
        assert_eq!(parsed2.dock_all_apps_layout, DockAllAppsLayout::CompactGrid);
    }
}
