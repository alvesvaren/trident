//! The colours a rendered diagram uses. They match the tokens in `web/src/index.css`, so a file
//! rendered here looks like the editor's export.

use clap::ValueEnum;
use trident_core::scene::Tone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

pub struct Palette {
    pub canvas: &'static str,
    pub node_bg: &'static str,
    pub group_bg: &'static str,
    pub node_rule: &'static str,
    pub text: &'static str,
    pub edge: &'static str,
    pub marker_fill: &'static str,
    tones: [ToneColors; 8],
}

/// Border and title colour of one tone family.
#[derive(Clone, Copy)]
pub struct ToneColors {
    pub border: &'static str,
    pub title: &'static str,
}

const fn tone(border: &'static str, title: &'static str) -> ToneColors {
    ToneColors { border, title }
}

impl Palette {
    pub fn tone(&self, tone: Tone) -> ToneColors {
        // Records share the struct colours, as in the editor.
        let family = match tone {
            Tone::Class => 0,
            Tone::Interface => 1,
            Tone::Enum => 2,
            Tone::Struct | Tone::Record => 3,
            Tone::Trait => 4,
            Tone::Object => 5,
            Tone::Shape => 6,
            Tone::Group => 7,
        };
        self.tones[family]
    }
}

const LIGHT: Palette = Palette {
    canvas: "#f5f5f5",
    node_bg: "#ffffff",
    group_bg: "#fafafa",
    node_rule: "#d4d4d4",
    text: "#525252",
    edge: "#737373",
    marker_fill: "#ffffff",
    tones: [
        tone("#a3a3a3", "#1d4ed8"),
        tone("#16a34a", "#15803d"),
        tone("#9333ea", "#7e22ce"),
        tone("#ea580c", "#c2410c"),
        tone("#0891b2", "#0e7490"),
        tone("#ca8a04", "#a16207"),
        tone("#737373", "#262626"),
        tone("#d4d4d4", "#525252"),
    ],
};

const DARK: Palette = Palette {
    canvas: "#171717",
    node_bg: "#262626",
    group_bg: "#1f1f1f",
    node_rule: "#404040",
    text: "#a3a3a3",
    edge: "#8a8a8a",
    marker_fill: "#1e1e1e",
    tones: [
        tone("#525252", "#93c5fd"),
        tone("#22c55e", "#86efac"),
        tone("#a855f7", "#d8b4fe"),
        tone("#f97316", "#fdba74"),
        tone("#06b6d4", "#67e8f9"),
        tone("#eab308", "#fde047"),
        tone("#737373", "#d4d4d4"),
        tone("#404040", "#a3a3a3"),
    ],
};

impl Theme {
    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Light => &LIGHT,
            Theme::Dark => &DARK,
        }
    }
}
