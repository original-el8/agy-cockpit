//! 24-bit TrueColor themes, pill/split-pill geometry, color gradients, and tmux bar sync.

use std::env;
use std::fs;
use std::process::{Command, Stdio};

pub type Rgb = (u8, u8, u8);

pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const BLOCKS: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];

pub const DEFAULT_THEME_NAME: &str = "midnight";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapStyle {
    Round,
    Block,
}

impl CapStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "round" => Some(Self::Round),
            "block" => Some(Self::Block),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Block => "block",
        }
    }

    pub fn caps(self) -> (&'static str, &'static str) {
        match self {
            Self::Round => ("\u{e0b6}", "\u{e0b4}"),
            Self::Block => ("▐", "▌"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryMode {
    Auto,
    On,
    Off,
}

impl BatteryMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub desc: &'static str,
    pub border: Rgb,
    pub sep: Rgb,
    pub muted: Rgb,
    pub subtext: Rgb,
    pub text: Rgb,
    pub specular: Rgb,
    pub track_bg: Rgb,
    pub pill_bg: Rgb,
    pub hero_bg: Rgb,
    pub pace_tick: Rgb,
    #[allow(dead_code)]
    pub idle_bar: Rgb,
    pub ok: Rgb,
    pub aqua: Rgb,
    pub cyan: Rgb,
    pub blue: Rgb,
    pub violet: Rgb,
    pub amber: Rgb,
    pub coral: Rgb,
    pub crimson: Rgb,
    pub gemini: [Rgb; 4],
    pub gemini_think: [Rgb; 4],
    pub gemini_tool: [Rgb; 4],
    pub silicon: [Rgb; 3],
    pub usage: [(f64, Rgb); 6],
    pub temp: [(f64, Rgb); 6],
    /// Signature tmux accent slots: (primary, secondary, copy)
    pub tmux_accents: (AccentSlot, AccentSlot, AccentSlot),
}

#[derive(Clone, Copy, Debug)]
pub enum AccentSlot {
    Ok,
    Aqua,
    Subtext,
    Blue,
    Violet,
    Amber,
}

impl Theme {
    pub fn slot(&self, s: AccentSlot) -> Rgb {
        match s {
            AccentSlot::Ok => self.ok,
            AccentSlot::Aqua => self.aqua,
            AccentSlot::Subtext => self.subtext,
            AccentSlot::Blue => self.blue,
            AccentSlot::Violet => self.violet,
            AccentSlot::Amber => self.amber,
        }
    }

    pub fn state_accent(&self, state: &str) -> Rgb {
        match state.to_ascii_lowercase().as_str() {
            "idle" => self.ok,
            "working" => self.aqua,
            "thinking" | "reviewing" => self.amber,
            "tool_use" => self.violet,
            "authenticating" => self.cyan,
            "initializing" => self.blue,
            "error" => self.crimson,
            _ => self.aqua,
        }
    }
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "midnight",
        desc: "Deep cobalt-slate glass with ice-cyan, violet & gold (colorblind-friendly)",
        border: (66, 84, 122),
        sep: (76, 94, 134),
        muted: (128, 146, 182),
        subtext: (176, 196, 230),
        text: (230, 244, 255),
        specular: (246, 252, 255),
        track_bg: (14, 19, 32),
        pill_bg: (25, 34, 56),
        hero_bg: (36, 49, 80),
        pace_tick: (110, 134, 178),
        idle_bar: (58, 76, 114),
        ok: (94, 234, 212),
        aqua: (56, 217, 245),
        cyan: (56, 189, 248),
        blue: (108, 168, 255),
        violet: (167, 139, 250),
        amber: (251, 191, 36),
        coral: (251, 113, 133),
        crimson: (244, 63, 94),
        gemini: [(96, 165, 250), (138, 148, 255), (174, 140, 252), (56, 217, 245)],
        gemini_think: [(167, 139, 250), (212, 152, 255), (251, 191, 36), (56, 217, 245)],
        gemini_tool: [(147, 112, 255), (96, 165, 250), (56, 217, 245), (94, 234, 212)],
        silicon: [(94, 234, 212), (56, 217, 245), (108, 168, 255)],
        usage: [
            (0.00, (94, 234, 212)),
            (0.32, (56, 200, 248)),
            (0.58, (118, 160, 255)),
            (0.76, (251, 191, 36)),
            (0.90, (251, 113, 133)),
            (1.00, (244, 63, 94)),
        ],
        temp: [
            (0.00, (56, 189, 248)),
            (0.35, (94, 234, 212)),
            (0.62, (168, 212, 255)),
            (0.76, (251, 191, 36)),
            (0.90, (251, 113, 133)),
            (1.00, (244, 63, 94)),
        ],
        tmux_accents: (AccentSlot::Aqua, AccentSlot::Blue, AccentSlot::Ok),
    },
    Theme {
        name: "obsidian",
        desc: "Neutral carbon-graphite glass with silver, ice-cyan & amber accents",
        border: (82, 88, 102),
        sep: (92, 98, 114),
        muted: (140, 148, 164),
        subtext: (188, 196, 210),
        text: (238, 242, 248),
        specular: (252, 254, 255),
        track_bg: (17, 19, 24),
        pill_bg: (31, 35, 43),
        hero_bg: (44, 49, 60),
        pace_tick: (122, 130, 146),
        idle_bar: (70, 76, 90),
        ok: (94, 234, 212),
        aqua: (86, 216, 240),
        cyan: (96, 196, 248),
        blue: (128, 178, 255),
        violet: (180, 156, 252),
        amber: (250, 196, 68),
        coral: (250, 118, 136),
        crimson: (244, 68, 96),
        gemini: [(128, 178, 255), (164, 164, 255), (192, 156, 252), (86, 216, 240)],
        gemini_think: [(180, 156, 252), (220, 168, 255), (250, 196, 68), (86, 216, 240)],
        gemini_tool: [(162, 134, 252), (128, 178, 255), (86, 216, 240), (94, 234, 212)],
        silicon: [(200, 214, 232), (128, 206, 244), (94, 234, 212)],
        usage: [
            (0.00, (108, 228, 214)),
            (0.35, (86, 202, 245)),
            (0.60, (148, 172, 255)),
            (0.78, (250, 196, 68)),
            (0.90, (250, 118, 136)),
            (1.00, (244, 68, 96)),
        ],
        temp: [
            (0.00, (96, 196, 248)),
            (0.35, (108, 228, 214)),
            (0.62, (192, 210, 232)),
            (0.76, (250, 196, 68)),
            (0.90, (250, 118, 136)),
            (1.00, (244, 68, 96)),
        ],
        tmux_accents: (AccentSlot::Aqua, AccentSlot::Subtext, AccentSlot::Ok),
    },
    Theme {
        name: "tokyo",
        desc: "Tokyo Night violet-indigo glass with neon magenta, hyper-blue & spring-teal",
        border: (86, 95, 137),
        sep: (98, 108, 152),
        muted: (138, 148, 194),
        subtext: (182, 192, 232),
        text: (212, 224, 255),
        specular: (244, 248, 255),
        track_bg: (22, 22, 34),
        pill_bg: (38, 42, 66),
        hero_bg: (56, 62, 96),
        pace_tick: (122, 134, 184),
        idle_bar: (72, 80, 118),
        ok: (115, 218, 202),
        aqua: (125, 207, 255),
        cyan: (42, 195, 222),
        blue: (122, 162, 247),
        violet: (210, 130, 255),
        amber: (255, 158, 100),
        coral: (247, 118, 142),
        crimson: (255, 76, 120),
        gemini: [(210, 130, 255), (187, 154, 247), (122, 162, 247), (115, 218, 202)],
        gemini_think: [(247, 118, 142), (210, 130, 255), (255, 158, 100), (125, 207, 255)],
        gemini_tool: [(210, 130, 255), (247, 118, 142), (125, 207, 255), (115, 218, 202)],
        silicon: [(115, 218, 202), (125, 207, 255), (210, 130, 255)],
        usage: [
            (0.00, (115, 218, 202)),
            (0.32, (125, 207, 255)),
            (0.58, (187, 154, 247)),
            (0.76, (255, 158, 100)),
            (0.90, (247, 118, 142)),
            (1.00, (255, 76, 120)),
        ],
        temp: [
            (0.00, (125, 207, 255)),
            (0.35, (115, 218, 202)),
            (0.62, (187, 154, 247)),
            (0.76, (255, 158, 100)),
            (0.90, (247, 118, 142)),
            (1.00, (255, 76, 120)),
        ],
        tmux_accents: (AccentSlot::Blue, AccentSlot::Violet, AccentSlot::Ok),
    },
    Theme {
        name: "synthwave",
        desc: "Outrun plum-violet glass with hot neon magenta, laser cyan & sunset gold",
        border: (112, 72, 148),
        sep: (128, 84, 166),
        muted: (168, 132, 202),
        subtext: (212, 184, 238),
        text: (248, 234, 255),
        specular: (255, 248, 255),
        track_bg: (24, 14, 36),
        pill_bg: (44, 25, 66),
        hero_bg: (64, 36, 94),
        pace_tick: (146, 102, 186),
        idle_bar: (86, 52, 120),
        ok: (0, 245, 212),
        aqua: (56, 238, 255),
        cyan: (0, 224, 255),
        blue: (142, 168, 255),
        violet: (255, 92, 214),
        amber: (255, 198, 56),
        coral: (255, 102, 146),
        crimson: (255, 46, 108),
        gemini: [(255, 92, 214), (212, 116, 255), (56, 238, 255), (0, 245, 212)],
        gemini_think: [(255, 198, 56), (255, 102, 146), (255, 92, 214), (56, 238, 255)],
        gemini_tool: [(255, 92, 214), (255, 198, 56), (0, 245, 212), (56, 238, 255)],
        silicon: [(0, 245, 212), (56, 238, 255), (255, 92, 214)],
        usage: [
            (0.00, (0, 245, 212)),
            (0.32, (56, 238, 255)),
            (0.58, (255, 92, 214)),
            (0.76, (255, 198, 56)),
            (0.90, (255, 102, 146)),
            (1.00, (255, 46, 108)),
        ],
        temp: [
            (0.00, (56, 238, 255)),
            (0.35, (0, 245, 212)),
            (0.62, (212, 146, 255)),
            (0.76, (255, 198, 56)),
            (0.90, (255, 102, 146)),
            (1.00, (255, 46, 108)),
        ],
        tmux_accents: (AccentSlot::Violet, AccentSlot::Ok, AccentSlot::Aqua),
    },
    Theme {
        name: "jade",
        desc: "Deep emerald-pine glass with luminous jade, seafoam & warm gold",
        border: (56, 102, 92),
        sep: (68, 118, 106),
        muted: (118, 164, 152),
        subtext: (168, 212, 198),
        text: (228, 250, 242),
        specular: (244, 255, 250),
        track_bg: (11, 23, 21),
        pill_bg: (21, 41, 37),
        hero_bg: (31, 60, 54),
        pace_tick: (94, 144, 132),
        idle_bar: (46, 82, 74),
        ok: (74, 238, 166),
        aqua: (94, 242, 212),
        cyan: (86, 216, 238),
        blue: (122, 214, 236),
        violet: (166, 238, 142),
        amber: (251, 196, 56),
        coral: (251, 126, 118),
        crimson: (244, 72, 94),
        gemini: [(74, 238, 166), (94, 242, 212), (86, 216, 238), (166, 238, 142)],
        gemini_think: [(251, 196, 56), (166, 238, 142), (94, 242, 212), (86, 216, 238)],
        gemini_tool: [(166, 238, 142), (74, 238, 166), (94, 242, 212), (251, 196, 56)],
        silicon: [(166, 238, 142), (74, 238, 166), (94, 242, 212)],
        usage: [
            (0.00, (74, 238, 166)),
            (0.32, (94, 242, 212)),
            (0.58, (166, 238, 142)),
            (0.76, (251, 196, 56)),
            (0.90, (251, 126, 118)),
            (1.00, (244, 72, 94)),
        ],
        temp: [
            (0.00, (86, 216, 238)),
            (0.35, (94, 242, 212)),
            (0.62, (166, 238, 142)),
            (0.76, (251, 196, 56)),
            (0.90, (251, 126, 118)),
            (1.00, (244, 72, 94)),
        ],
        tmux_accents: (AccentSlot::Ok, AccentSlot::Aqua, AccentSlot::Aqua),
    },
    Theme {
        name: "nord",
        desc: "Arctic polar-slate glass with frost cyan, glacier blue & aurora hues",
        border: (78, 88, 110),
        sep: (90, 102, 126),
        muted: (136, 150, 174),
        subtext: (184, 196, 216),
        text: (232, 236, 244),
        specular: (246, 249, 254),
        track_bg: (28, 33, 44),
        pill_bg: (42, 49, 64),
        hero_bg: (55, 64, 82),
        pace_tick: (120, 134, 160),
        idle_bar: (74, 84, 106),
        ok: (143, 188, 187),
        aqua: (136, 192, 208),
        cyan: (129, 161, 193),
        blue: (129, 161, 193),
        violet: (180, 142, 173),
        amber: (235, 203, 139),
        coral: (208, 135, 112),
        crimson: (191, 97, 106),
        gemini: [(129, 161, 193), (154, 152, 184), (180, 142, 173), (136, 192, 208)],
        gemini_think: [(180, 142, 173), (235, 203, 139), (136, 192, 208), (143, 188, 187)],
        gemini_tool: [(180, 142, 173), (129, 161, 193), (136, 192, 208), (143, 188, 187)],
        silicon: [(143, 188, 187), (136, 192, 208), (129, 161, 193)],
        usage: [
            (0.00, (143, 188, 187)),
            (0.32, (136, 192, 208)),
            (0.58, (129, 161, 193)),
            (0.76, (235, 203, 139)),
            (0.90, (208, 135, 112)),
            (1.00, (191, 97, 106)),
        ],
        temp: [
            (0.00, (136, 192, 208)),
            (0.35, (143, 188, 187)),
            (0.62, (182, 194, 212)),
            (0.76, (235, 203, 139)),
            (0.90, (208, 135, 112)),
            (1.00, (191, 97, 106)),
        ],
        tmux_accents: (AccentSlot::Aqua, AccentSlot::Blue, AccentSlot::Ok),
    },
    Theme {
        name: "catppuccin",
        desc: "Catppuccin Mocha velvet glass with sapphire, lavender, mauve & peach",
        border: (90, 94, 118),
        sep: (102, 108, 134),
        muted: (150, 156, 184),
        subtext: (190, 198, 226),
        text: (208, 218, 246),
        specular: (242, 246, 255),
        track_bg: (22, 22, 35),
        pill_bg: (38, 39, 58),
        hero_bg: (52, 54, 78),
        pace_tick: (130, 136, 162),
        idle_bar: (74, 78, 100),
        ok: (148, 226, 213),
        aqua: (137, 220, 235),
        cyan: (116, 199, 236),
        blue: (137, 180, 250),
        violet: (203, 166, 247),
        amber: (249, 226, 175),
        coral: (250, 179, 135),
        crimson: (243, 139, 168),
        gemini: [(137, 180, 250), (180, 190, 254), (203, 166, 247), (137, 220, 235)],
        gemini_think: [(203, 166, 247), (249, 226, 175), (250, 179, 135), (137, 220, 235)],
        gemini_tool: [(203, 166, 247), (137, 180, 250), (116, 199, 236), (148, 226, 213)],
        silicon: [(148, 226, 213), (137, 220, 235), (137, 180, 250)],
        usage: [
            (0.00, (148, 226, 213)),
            (0.32, (116, 199, 236)),
            (0.58, (180, 190, 254)),
            (0.76, (249, 226, 175)),
            (0.90, (250, 179, 135)),
            (1.00, (243, 139, 168)),
        ],
        temp: [
            (0.00, (116, 199, 236)),
            (0.35, (148, 226, 213)),
            (0.62, (186, 194, 222)),
            (0.76, (249, 226, 175)),
            (0.90, (250, 179, 135)),
            (1.00, (243, 139, 168)),
        ],
        tmux_accents: (AccentSlot::Violet, AccentSlot::Blue, AccentSlot::Ok),
    },
    Theme {
        name: "amber",
        desc: "Avionics flight-deck charcoal with warm amber-gold, ivory & cool ice",
        border: (100, 90, 76),
        sep: (112, 100, 84),
        muted: (156, 144, 128),
        subtext: (204, 192, 174),
        text: (246, 238, 224),
        specular: (255, 250, 238),
        track_bg: (19, 17, 15),
        pill_bg: (36, 33, 28),
        hero_bg: (50, 45, 38),
        pace_tick: (140, 126, 106),
        idle_bar: (80, 72, 62),
        ok: (124, 212, 226),
        aqua: (246, 192, 86),
        cyan: (110, 202, 238),
        blue: (132, 196, 240),
        violet: (232, 162, 114),
        amber: (248, 184, 62),
        coral: (242, 122, 92),
        crimson: (238, 78, 86),
        gemini: [(248, 184, 62), (242, 152, 84), (246, 212, 136), (124, 212, 226)],
        gemini_think: [(246, 212, 136), (248, 184, 62), (242, 122, 92), (124, 212, 226)],
        gemini_tool: [(242, 152, 84), (248, 184, 62), (110, 202, 238), (124, 212, 226)],
        silicon: [(246, 212, 136), (248, 184, 62), (232, 162, 114)],
        usage: [
            (0.00, (124, 212, 226)),
            (0.35, (236, 206, 138)),
            (0.62, (248, 184, 62)),
            (0.80, (242, 128, 82)),
            (0.92, (240, 96, 90)),
            (1.00, (238, 68, 84)),
        ],
        temp: [
            (0.00, (110, 202, 238)),
            (0.35, (158, 216, 218)),
            (0.62, (236, 206, 138)),
            (0.76, (248, 184, 62)),
            (0.90, (242, 122, 92)),
            (1.00, (238, 68, 84)),
        ],
        tmux_accents: (AccentSlot::Amber, AccentSlot::Violet, AccentSlot::Ok),
    },
    Theme {
        name: "cyberpunk",
        desc: "Night City OLED-black glass with cyber yellow, neon pink, cyan & acid green",
        border: (74, 78, 96),
        sep: (88, 92, 114),
        muted: (138, 144, 168),
        subtext: (196, 202, 220),
        text: (246, 248, 255),
        specular: (255, 255, 240),
        track_bg: (9, 9, 13),
        pill_bg: (18, 19, 25),
        hero_bg: (28, 30, 40),
        pace_tick: (118, 124, 150),
        idle_bar: (56, 60, 76),
        ok: (0, 255, 159),
        aqua: (5, 217, 232),
        cyan: (0, 240, 255),
        blue: (64, 196, 255),
        violet: (255, 42, 109),
        amber: (252, 238, 10),
        coral: (255, 107, 53),
        crimson: (255, 32, 78),
        gemini: [(252, 238, 10), (255, 42, 109), (5, 217, 232), (0, 255, 159)],
        gemini_think: [(252, 238, 10), (255, 107, 53), (255, 42, 109), (5, 217, 232)],
        gemini_tool: [(255, 42, 109), (252, 238, 10), (5, 217, 232), (0, 255, 159)],
        silicon: [(0, 255, 159), (5, 217, 232), (252, 238, 10)],
        usage: [
            (0.00, (0, 255, 159)),
            (0.30, (5, 217, 232)),
            (0.58, (252, 238, 10)),
            (0.78, (255, 107, 53)),
            (0.90, (255, 42, 109)),
            (1.00, (255, 32, 78)),
        ],
        temp: [
            (0.00, (5, 217, 232)),
            (0.35, (0, 255, 159)),
            (0.60, (252, 238, 10)),
            (0.78, (255, 107, 53)),
            (0.90, (255, 42, 109)),
            (1.00, (255, 32, 78)),
        ],
        tmux_accents: (AccentSlot::Amber, AccentSlot::Violet, AccentSlot::Ok),
    },
];

pub fn find_theme(name: &str) -> Option<&'static Theme> {
    let key = name.trim().to_ascii_lowercase();
    THEMES.iter().find(|t| t.name == key)
}

pub fn default_theme() -> &'static Theme {
    find_theme(DEFAULT_THEME_NAME).unwrap_or(&THEMES[0])
}

pub fn fg(c: Rgb) -> String {
    format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2)
}

pub fn bg(c: Rgb) -> String {
    format!("\x1b[48;2;{};{};{}m", c.0, c.1, c.2)
}

pub fn rgb_hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

pub fn lerp_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    (
        (a.0 as f64 + (b.0 as f64 - a.0 as f64) * t).round() as u8,
        (a.1 as f64 + (b.1 as f64 - a.1 as f64) * t).round() as u8,
        (a.2 as f64 + (b.2 as f64 - a.2 as f64) * t).round() as u8,
    )
}

pub fn sample_gradient(stops: &[(f64, Rgb)], t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let span = t1 - t0;
            let local = if span <= 0.0 { 0.0 } else { (t - t0) / span };
            return lerp_rgb(c0, c1, local);
        }
    }
    stops[stops.len() - 1].1
}

pub fn sample_loop_palette(stops: &[Rgb], phase: f64) -> Rgb {
    let m = stops.len();
    let frac_phase = phase.rem_euclid(1.0);
    let pos = frac_phase * m as f64;
    let i0 = (pos.floor() as usize) % m;
    let i1 = (i0 + 1) % m;
    lerp_rgb(stops[i0], stops[i1], pos - pos.floor())
}

pub fn gradient_text(text: &str, stops: &[Rgb], bold: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len().saturating_sub(1).max(1) as f64;
    let m = stops.len().saturating_sub(1);
    let mut out = String::with_capacity(text.len() * 22);
    if bold {
        out.push_str(BOLD);
    }
    for (idx, ch) in chars.iter().enumerate() {
        let pos = (idx as f64 / n) * m as f64;
        let i0 = (pos.floor() as usize).min(m.saturating_sub(1));
        let frac = pos - i0 as f64;
        let col = lerp_rgb(stops[i0], stops[(i0 + 1).min(m)], frac);
        out.push_str(&fg(col));
        out.push(*ch);
    }
    out.push_str(RESET);
    out
}

pub fn animated_gradient_text(
    text: &str,
    stops: &[Rgb],
    specular: Rgb,
    now: f64,
    speed: f64,
    glint: bool,
    bold: bool,
) -> String {
    if text.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let cycle_len = n as f64 + 4.5;
    let glint_pos = (now * 3.4).rem_euclid(cycle_len);

    let mut out = String::with_capacity(text.len() * 24);
    if bold {
        out.push_str(BOLD);
    }
    for (idx, ch) in chars.iter().enumerate() {
        let phase = (idx as f64 / (n as f64 * 1.15).max(1.0)) - (now * speed);
        let mut col = sample_loop_palette(stops, phase);
        if glint {
            let dist = (idx as f64 - glint_pos).abs();
            if dist < 1.35 {
                let boost = ((dist / 1.35) * (std::f64::consts::PI / 2.0)).cos().powi(2);
                col = lerp_rgb(col, specular, boost * 0.82);
            }
        }
        out.push_str(&fg(col));
        out.push(*ch);
    }
    out.push_str(RESET);
    out
}

/// Display column width of an ANSI-styled string.
pub fn visible_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut width = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'm' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        if let Ok(rest) = std::str::from_utf8(&bytes[i..])
            && let Some(ch) = rest.chars().next()
        {
            width += char_display_width(ch);
            i += ch.len_utf8();
        } else {
            i += 1;
        }
    }
    width
}

#[cfg(test)]
pub fn strip_ansi(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut out = String::with_capacity(s.len());
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'm' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        if let Ok(rest) = std::str::from_utf8(&bytes[i..])
            && let Some(ch) = rest.chars().next()
        {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            i += 1;
        }
    }
    out
}

fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    if cp == 0 || (0x0300..=0x036F).contains(&cp) || (0xFE00..=0xFE0F).contains(&cp) {
        return 0;
    }
    // Wide East Asian ranges & emoji blocks
    if (0x1100..=0x115F).contains(&cp)
        || (0x2E80..=0xA4CF).contains(&cp)
        || (0xAC00..=0xD7A3).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE10..=0xFE19).contains(&cp)
        || (0xFE30..=0xFE6F).contains(&cp)
        || (0xFF00..=0xFF60).contains(&cp)
        || (0xFFE0..=0xFFE6).contains(&cp)
        || (0x1F300..=0x1FAFF).contains(&cp)
    {
        return 2;
    }
    1
}

pub fn pad_ansi_right(text: &str, width: usize) -> String {
    let v = visible_len(text);
    if v >= width {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + (width - v));
    out.push_str(text);
    for _ in 0..(width - v) {
        out.push(' ');
    }
    out
}

pub fn render_pill(
    content: &str,
    surface: Rgb,
    caps: CapStyle,
    accent: Option<Rgb>,
    tight: bool,
) -> String {
    let (cap_l, cap_r) = caps.caps();
    let bg_seq = bg(surface);
    let body = content.replace(RESET, &format!("{}{}", RESET, bg_seq));
    let pad = if tight { "" } else { " " };
    let left_col = match caps {
        CapStyle::Round => surface,
        CapStyle::Block => accent.unwrap_or(surface),
    };
    format!(
        "{}{}{}{}{}{}{}{}{}{}{}",
        fg(left_col),
        cap_l,
        RESET,
        bg_seq,
        pad,
        body,
        pad,
        RESET,
        fg(surface),
        cap_r,
        RESET
    )
}

pub fn render_split_pill(
    head: &str,
    tail: &str,
    head_bg: Rgb,
    tail_bg: Rgb,
    sep_col: Rgb,
    caps: CapStyle,
    tight: bool,
) -> String {
    if tail.is_empty() {
        return render_pill(head, head_bg, caps, None, tight);
    }
    let (cap_l, cap_r) = caps.caps();
    let h_bg = bg(head_bg);
    let t_bg = bg(tail_bg);
    let h_body = head.replace(RESET, &format!("{}{}", RESET, h_bg));
    let t_body = tail.replace(RESET, &format!("{}{}", RESET, t_bg));
    let pad = if tight { "" } else { " " };

    match caps {
        CapStyle::Round => {
            let sep = format!("{}{}{}\u{e0b0}{}{}", RESET, fg(head_bg), t_bg, RESET, t_bg);
            format!(
                "{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
                fg(head_bg),
                cap_l,
                RESET,
                h_bg,
                pad,
                h_body,
                pad,
                sep,
                pad,
                t_body,
                pad,
                RESET,
                fg(tail_bg),
                cap_r,
                RESET
            )
        }
        CapStyle::Block => {
            let sep = format!("{}{} {}│{}{} ", RESET, t_bg, fg(sep_col), RESET, t_bg);
            format!(
                "{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
                fg(head_bg),
                cap_l,
                RESET,
                h_bg,
                pad,
                h_body,
                pad,
                sep,
                t_body,
                pad,
                RESET,
                fg(tail_bg),
                cap_r,
                RESET
            )
        }
    }
}

/// Sync the running tmux server's top pill bar, borders, and menus to match `theme` and `caps`.
pub fn sync_tmux_theme(
    theme: &'static Theme,
    caps: CapStyle,
    state_path: &std::path::Path,
    bin_cmd: &str,
    force: bool,
) -> bool {
    let tmux_env = match env::var("TMUX") {
        Ok(v) if !v.is_empty() => v,
        _ => return false,
    };

    let stamp = format!("{}:{}:{}", theme.name, caps.name(), tmux_env);
    if !force
        && let Ok(existing) = fs::read_to_string(state_path)
        && existing.lines().next().unwrap_or("").trim() == stamp
    {
        return true;
    }

    let (cap_l, cap_r) = caps.caps();
    let (pri_s, sec_s, copy_s) = theme.tmux_accents;

    let track = rgb_hex(theme.track_bg);
    let pill = rgb_hex(theme.pill_bg);
    let hero = rgb_hex(theme.hero_bg);
    let border = rgb_hex(theme.border);
    let inactive_border = rgb_hex(lerp_rgb(theme.track_bg, theme.border, 0.45));
    let muted = rgb_hex(theme.muted);
    let sub = rgb_hex(theme.subtext);
    let text = rgb_hex(theme.text);
    let primary = rgb_hex(theme.slot(pri_s));
    let secondary = rgb_hex(theme.slot(sec_s));
    let copy_col = rgb_hex(theme.slot(copy_s));
    let sync_col = rgb_hex(theme.coral);
    let amber = rgb_hex(theme.amber);
    let home_dir = env::var("HOME").unwrap_or_else(|_| "/".into());

    let status_left = format!(
        "#{{?client_prefix,\
#[fg={primary}]#[bg=default]{cap_l}#[fg={track}]#[bg={primary}]#[bold] ▸ PREFIX #[nobold]#[fg={primary}]#[bg=default]{cap_r},\
#{{?pane_in_mode,\
#[fg={copy_col}]#[bg=default]{cap_l}#[fg={track}]#[bg={copy_col}]#[bold] ◈ COPY #[nobold]#[fg={copy_col}]#[bg=default]{cap_r},\
#{{?pane_synchronized,\
#[fg={sync_col}]#[bg=default]{cap_l}#[fg={track}]#[bg={sync_col}]#[bold] ↯ SYNC #[nobold]#[fg={sync_col}]#[bg=default]{cap_r},\
#[fg={hero}]#[bg=default]{cap_l}#[fg={primary}]#[bg={hero}]#[bold] ◈ #[fg={text}]#S #[nobold]#[fg={hero}]#[bg=default]{cap_r}}}}}}} "
    );

    let dir_cond = format!(
        "#{{?#{{||:#{{==:#W,agy}},#{{||:#{{==:#W,bash}},#{{==:#W,zsh}}}}}},\
#[fg={muted}]·#{{?#{{==:#{{pane_current_path}},{home_dir}}},~,#{{b:pane_current_path}}}},}}"
    );
    let dir_cond_active = format!(
        "#{{?#{{||:#{{==:#W,agy}},#{{||:#{{==:#W,bash}},#{{==:#W,zsh}}}}}},\
#[fg={secondary}]#[nobold]·#{{?#{{==:#{{pane_current_path}},{home_dir}}},~,#{{b:pane_current_path}}}},}}"
    );

    let win_fmt = format!(
        "#[fg={pill}]#[bg=default]{cap_l}\
#{{?@agy_busy,#[fg={primary}]#[bg={pill}]#[bold] ◆ #[nobold]#[fg={muted}]#I ,#[fg={muted}]#[bg={pill}] #I }}\
#[fg={sub}]#[bg={pill}]#W{dir_cond}\
#{{?window_zoomed_flag, #[fg={secondary}]⊕,}} \
#[fg={pill}]#[bg=default]{cap_r}"
    );

    let win_cur_fmt = format!(
        "#[fg={hero}]#[bg=default]{cap_l}\
#[fg={primary}]#[bg={hero}]#[bold] ● #I \
#[fg={text}]#[bg={hero}]#[bold]#W{dir_cond_active}\
#{{?window_zoomed_flag, #[fg={copy_col}]#[bold]⊕,}} \
#[nobold]#[fg={hero}]#[bg=default]{cap_r}"
    );

    let status_right = format!(
        "#({bin_cmd} --tmux-activity #{{pane_id}})\
#[range=user|corona]#[fg={pill}]#[bg=default]{cap_l}#[fg={amber}]#[bg={pill}] 🔥 #[fg={pill}]#[bg=default]{cap_r}#[range=right] \
#[fg={pill}]#[bg=default]{cap_l}#[fg={primary}]#[bg={pill}]#[bold] ⬡ #[fg={secondary}]#h #[nobold]#[fg={pill}]#[bg=default]{cap_r} \
#[fg={hero}]#[bg=default]{cap_l}#[fg={muted}]#[bg={hero}] %a #[fg={text}]#[bold]%H:%M #[nobold]#[fg={hero}]#[bg=default]{cap_r}"
    );

    let settings: [(&str, String); 18] = [
        ("status-interval", "1".into()),
        ("status-style", format!("bg=default,fg={sub}")),
        ("status-left", status_left),
        ("window-status-format", win_fmt),
        ("window-status-current-format", win_cur_fmt),
        ("window-status-activity-style", format!("fg={primary},bg=default")),
        ("window-status-bell-style", format!("fg={sync_col},bg=default,bold")),
        ("status-right", status_right),
        ("pane-border-style", format!("fg={inactive_border}")),
        ("pane-active-border-style", format!("fg={primary}")),
        ("message-style", format!("bg={hero},fg={primary},bold")),
        ("message-command-style", format!("bg={pill},fg={copy_col},bold")),
        ("mode-style", format!("bg={hero},fg={primary},bold")),
        ("menu-style", format!("bg={pill},fg={text}")),
        ("menu-selected-style", format!("bg={primary},fg={track},bold")),
        ("menu-border-style", format!("fg={border},bg={pill}")),
        ("popup-border-style", format!("fg={border}")),
        ("clock-mode-colour", primary),
    ];

    let mut cmd = Command::new("tmux");
    for (idx, (opt, val)) in settings.iter().enumerate() {
        if idx > 0 {
            cmd.arg(";");
        }
        cmd.args(["set-option", "-g", opt, val]);
    }
    let ok = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return false;
    }

    if let Some(parent) = state_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = state_path.with_extension(format!("{}.tmp", std::process::id()));
    if fs::write(&tmp, format!("{stamp}\n")).is_ok() {
        let _ = fs::rename(&tmp, state_path);
    }
    true
}
