use egui::{Color32, Rounding, Stroke, Visuals};
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, AppLanguage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppThemeType {
    DarkGold,
    MidnightAzure,
    CrimsonNight,
    ArcticNord,
    EmeraldDusk,
    ForestGreen,
    Synthwave,
    RoyalPurple,
    Monochrome,
    SlateMist,
    WarmStone,
}

impl Default for AppThemeType {
    fn default() -> Self {
        Self::DarkGold
    }
}

impl AppThemeType {
    pub const ALL: [Self; 11] = [
        Self::DarkGold,
        Self::MidnightAzure,
        Self::CrimsonNight,
        Self::ArcticNord,
        Self::EmeraldDusk,
        Self::ForestGreen,
        Self::Synthwave,
        Self::RoyalPurple,
        Self::Monochrome,
        Self::SlateMist,
        Self::WarmStone,
    ];

    pub fn localized_desc(self, lang: AppLanguage) -> String {
        match self {
            Self::DarkGold => tr(lang, "Warm studio gold", "ذهبي داكن فخم"),
            Self::MidnightAzure => tr(lang, "Deep navy & ice", "كحلي وأزرق جليدي"),
            Self::CrimsonNight => tr(lang, "Charcoal & crimson", "فحمي وقرمزي"),
            Self::ArcticNord => tr(lang, "Cool Nordic slate", "رمادي شمالي هادئ"),
            Self::EmeraldDusk => tr(lang, "Teal emerald dusk", "زمردي تركوازي"),
            Self::ForestGreen => tr(lang, "Dark obsidian green", "أخضر داكن غني"),
            Self::Synthwave => tr(lang, "Neon retro studio", "نيون وردي حديث"),
            Self::RoyalPurple => tr(lang, "Deep royal violet", "بنفسجي ملكي"),
            Self::Monochrome => tr(lang, "Minimal graphite", "أحادي أنيق"),
            Self::SlateMist => tr(lang, "Semi-Light cool slate", "شبه فاتح رمادي بارد"),
            Self::WarmStone => tr(lang, "Semi-Light warm sand", "شبه فاتح دافئ"),
        }
    }

    pub fn data(self) -> AppThemeData {
        match self {
            Self::DarkGold => AppThemeData {
                name: "Dark Gold",
                is_light: false,
                background: hex(0x0E0F18),
                surface: hex(0x161826),
                surface_variant: hex(0x1E2235),
                card: hex(0x1A1E30),
                card_hover: hex(0x232942),
                primary: hex(0xE0B15A),
                primary_light: hex(0xF0CA7F),
                primary_dark: hex(0xB88A38),
                primary_subtle: rgba(0xE0, 0xB1, 0x5A, 60),
                on_primary: hex(0x101119),
                text_primary: hex(0xF4F5FA),
                text_secondary: hex(0xA6AFC6),
                text_hint: hex(0x707A94),
                success: hex(0x4ADE80),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0xFF, 0xFF, 0xFF, 22),
                border_active: rgba(0xE0, 0xB1, 0x5A, 128),
                sidebar_bg: hex(0x11121D),
                sidebar_active: rgba(0xE0, 0xB1, 0x5A, 48),
                mini_player_bg: hex(0x131522),
                preview: [hex(0x0E0F18), hex(0xE0B15A), hex(0x1E2235)],
            },
            Self::MidnightAzure => AppThemeData {
                name: "Midnight Azure",
                is_light: false,
                background: hex(0x091322),
                surface: hex(0x101E33),
                surface_variant: hex(0x172A46),
                card: hex(0x13243D),
                card_hover: hex(0x1B3252),
                primary: hex(0x38BDF8),
                primary_light: hex(0x7DD3FC),
                primary_dark: hex(0x0284C7),
                primary_subtle: rgba(0x38, 0xBD, 0xF8, 60),
                on_primary: hex(0x071220),
                text_primary: hex(0xF0F6FC),
                text_secondary: hex(0x93B4D8),
                text_hint: hex(0x6483A8),
                success: hex(0x4ADE80),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0x90, 0xCA, 0xF9, 22),
                border_active: rgba(0x38, 0xBD, 0xF8, 128),
                sidebar_bg: hex(0x07101C),
                sidebar_active: rgba(0x38, 0xBD, 0xF8, 48),
                mini_player_bg: hex(0x0C182B),
                preview: [hex(0x091322), hex(0x38BDF8), hex(0x172A46)],
            },
            Self::CrimsonNight => AppThemeData {
                name: "Crimson Night",
                is_light: false,
                background: hex(0x120E0F),
                surface: hex(0x1C1618),
                surface_variant: hex(0x281F22),
                card: hex(0x221A1C),
                card_hover: hex(0x2F2326),
                primary: hex(0xF43F5E),
                primary_light: hex(0xFB7185),
                primary_dark: hex(0xBE123C),
                primary_subtle: rgba(0xF4, 0x3F, 0x5E, 60),
                on_primary: hex(0xFFF5F6),
                text_primary: hex(0xF8F0F1),
                text_secondary: hex(0xC2A5AA),
                text_hint: hex(0x886D73),
                success: hex(0x4ADE80),
                error: hex(0xFB7185),
                warning: hex(0xFBBF24),
                border: rgba(0xFF, 0xCD, 0xD2, 22),
                border_active: rgba(0xF4, 0x3F, 0x5E, 132),
                sidebar_bg: hex(0x0E0B0C),
                sidebar_active: rgba(0xF4, 0x3F, 0x5E, 48),
                mini_player_bg: hex(0x161112),
                preview: [hex(0x120E0F), hex(0xF43F5E), hex(0x281F22)],
            },
            Self::ArcticNord => AppThemeData {
                name: "Arctic Nord",
                is_light: false,
                background: hex(0x242933),
                surface: hex(0x2E3440),
                surface_variant: hex(0x3B4252),
                card: hex(0x323947),
                card_hover: hex(0x3F485A),
                primary: hex(0x88C0D0),
                primary_light: hex(0xA3D5E3),
                primary_dark: hex(0x5E81AC),
                primary_subtle: rgba(0x88, 0xC0, 0xD0, 62),
                on_primary: hex(0x1B2028),
                text_primary: hex(0xECEFF4),
                text_secondary: hex(0xC5CEDE),
                text_hint: hex(0x8C97AD),
                success: hex(0xA3BE8C),
                error: hex(0xDF6C75),
                warning: hex(0xEBCB8B),
                border: rgba(0xEC, 0xEF, 0xF4, 24),
                border_active: rgba(0x88, 0xC0, 0xD0, 132),
                sidebar_bg: hex(0x1F242D),
                sidebar_active: rgba(0x88, 0xC0, 0xD0, 52),
                mini_player_bg: hex(0x272C37),
                preview: [hex(0x242933), hex(0x88C0D0), hex(0x3B4252)],
            },
            Self::EmeraldDusk => AppThemeData {
                name: "Emerald Dusk",
                is_light: false,
                background: hex(0x091611),
                surface: hex(0x10221B),
                surface_variant: hex(0x183127),
                card: hex(0x142A21),
                card_hover: hex(0x1C3A2E),
                primary: hex(0x34D399),
                primary_light: hex(0x6EE7B7),
                primary_dark: hex(0x059669),
                primary_subtle: rgba(0x34, 0xD3, 0x99, 60),
                on_primary: hex(0x06150F),
                text_primary: hex(0xECFDF5),
                text_secondary: hex(0x9AD0B7),
                text_hint: hex(0x63947E),
                success: hex(0x34D399),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0xA7, 0xF3, 0xD0, 22),
                border_active: rgba(0x34, 0xD3, 0x99, 128),
                sidebar_bg: hex(0x07120E),
                sidebar_active: rgba(0x34, 0xD3, 0x99, 48),
                mini_player_bg: hex(0x0C1C16),
                preview: [hex(0x091611), hex(0x34D399), hex(0x183127)],
            },
            Self::ForestGreen => AppThemeData {
                name: "Midnight Green",
                is_light: false,
                background: hex(0x0A0F0B),
                surface: hex(0x101A13),
                surface_variant: hex(0x18271D),
                card: hex(0x142118),
                card_hover: hex(0x1D3023),
                primary: hex(0x22C55E),
                primary_light: hex(0x4ADE80),
                primary_dark: hex(0x16A34A),
                primary_subtle: rgba(0x22, 0xC5, 0x5E, 58),
                on_primary: hex(0x051B0C),
                text_primary: hex(0xF0FDF4),
                text_secondary: hex(0x9BC7A9),
                text_hint: hex(0x638E71),
                success: hex(0x4ADE80),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0x86, 0xEF, 0xAC, 22),
                border_active: rgba(0x22, 0xC5, 0x5E, 132),
                sidebar_bg: hex(0x070C08),
                sidebar_active: rgba(0x22, 0xC5, 0x5E, 48),
                mini_player_bg: hex(0x0D1510),
                preview: [hex(0x0A0F0B), hex(0x22C55E), hex(0x18271D)],
            },
            Self::Synthwave => AppThemeData {
                name: "Synthwave",
                is_light: false,
                background: hex(0x150E22),
                surface: hex(0x1E1433),
                surface_variant: hex(0x2A1C46),
                card: hex(0x24183D),
                card_hover: hex(0x322254),
                primary: hex(0xF472B6),
                primary_light: hex(0xF9A8D4),
                primary_dark: hex(0xDB2777),
                primary_subtle: rgba(0xF4, 0x72, 0xB6, 62),
                on_primary: hex(0x160B21),
                text_primary: hex(0xFAF5FF),
                text_secondary: hex(0xC9A8E8),
                text_hint: hex(0x8E6DB0),
                success: hex(0x5EEAD4),
                error: hex(0xFB7185),
                warning: hex(0xFDE047),
                border: rgba(0xE9, 0xD5, 0xFF, 24),
                border_active: rgba(0xF4, 0x72, 0xB6, 132),
                sidebar_bg: hex(0x110B1B),
                sidebar_active: rgba(0xF4, 0x72, 0xB6, 52),
                mini_player_bg: hex(0x181028),
                preview: [hex(0x150E22), hex(0xF472B6), hex(0x5EEAD4)],
            },
            Self::RoyalPurple => AppThemeData {
                name: "Royal Purple",
                is_light: false,
                background: hex(0x100D1B),
                surface: hex(0x19142B),
                surface_variant: hex(0x241D3D),
                card: hex(0x1F1836),
                card_hover: hex(0x2B224A),
                primary: hex(0xA78BFA),
                primary_light: hex(0xC4B5FD),
                primary_dark: hex(0x7C3AED),
                primary_subtle: rgba(0xA7, 0x8B, 0xFA, 62),
                on_primary: hex(0x0F0B1A),
                text_primary: hex(0xF5F3FF),
                text_secondary: hex(0xB4A7D6),
                text_hint: hex(0x7C709E),
                success: hex(0x4ADE80),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0xDD, 0xD6, 0xFE, 22),
                border_active: rgba(0xA7, 0x8B, 0xFA, 132),
                sidebar_bg: hex(0x0C0914),
                sidebar_active: rgba(0xA7, 0x8B, 0xFA, 50),
                mini_player_bg: hex(0x130F21),
                preview: [hex(0x100D1B), hex(0xA78BFA), hex(0x241D3D)],
            },
            Self::Monochrome => AppThemeData {
                name: "Monochrome",
                is_light: false,
                background: hex(0x111214),
                surface: hex(0x191A1E),
                surface_variant: hex(0x23252B),
                card: hex(0x1E2025),
                card_hover: hex(0x2A2D34),
                primary: hex(0xE4E6EB),
                primary_light: hex(0xFFFFFF),
                primary_dark: hex(0xA0A5B0),
                primary_subtle: rgba(0xE4, 0xE6, 0xEB, 48),
                on_primary: hex(0x111214),
                text_primary: hex(0xF3F4F6),
                text_secondary: hex(0xA5AAB5),
                text_hint: hex(0x707580),
                success: hex(0x4ADE80),
                error: hex(0xF87171),
                warning: hex(0xFBBF24),
                border: rgba(0xFF, 0xFF, 0xFF, 22),
                border_active: rgba(0xE4, 0xE6, 0xEB, 128),
                sidebar_bg: hex(0x0D0E10),
                sidebar_active: rgba(0xE4, 0xE6, 0xEB, 40),
                mini_player_bg: hex(0x141518),
                preview: [hex(0x111214), hex(0xE4E6EB), hex(0x23252B)],
            },
            Self::SlateMist => AppThemeData {
                name: "Slate Mist",
                is_light: true,
                background: hex(0xD9E0E8),
                surface: hex(0xE4E9F0),
                surface_variant: hex(0xCFD8E3),
                card: hex(0xECEFF4),
                card_hover: hex(0xDFE6EF),
                primary: hex(0x2563EB),
                primary_light: hex(0x1D4ED8),
                primary_dark: hex(0x1E40AF),
                primary_subtle: rgba(0x25, 0x63, 0xEB, 36),
                on_primary: hex(0xF8FAFC),
                text_primary: hex(0x111827),
                text_secondary: hex(0x3B4758),
                text_hint: hex(0x5C697C),
                success: hex(0x15803D),
                error: hex(0xDC2626),
                warning: hex(0xB45309),
                border: rgba(0x0F, 0x17, 0x2A, 22),
                border_active: rgba(0x25, 0x63, 0xEB, 135),
                sidebar_bg: hex(0xD0D9E4),
                sidebar_active: rgba(0x25, 0x63, 0xEB, 34),
                mini_player_bg: hex(0xD3DCE6),
                preview: [hex(0xD9E0E8), hex(0x2563EB), hex(0xECEFF4)],
            },
            Self::WarmStone => AppThemeData {
                name: "Warm Stone",
                is_light: true,
                background: hex(0xDDD7CE),
                surface: hex(0xE6E1D9),
                surface_variant: hex(0xD3CCC1),
                card: hex(0xEFECE6),
                card_hover: hex(0xE2DCD2),
                primary: hex(0xB45309),
                primary_light: hex(0x92400E),
                primary_dark: hex(0x78350F),
                primary_subtle: rgba(0xB4, 0x53, 0x09, 36),
                on_primary: hex(0xFFFBF5),
                text_primary: hex(0x1F1A14),
                text_secondary: hex(0x4E453B),
                text_hint: hex(0x6F6559),
                success: hex(0x15803D),
                error: hex(0xC2410C),
                warning: hex(0xA16207),
                border: rgba(0x1F, 0x1A, 0x14, 22),
                border_active: rgba(0xB4, 0x53, 0x09, 135),
                sidebar_bg: hex(0xD5CEC4),
                sidebar_active: rgba(0xB4, 0x53, 0x09, 34),
                mini_player_bg: hex(0xD8D1C7),
                preview: [hex(0xDDD7CE), hex(0xB45309), hex(0xEFECE6)],
            },
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct AppThemeData {
    pub name: &'static str,
    pub is_light: bool,
    pub background: Color32,
    pub surface: Color32,
    pub surface_variant: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub primary: Color32,
    pub primary_light: Color32,
    pub primary_dark: Color32,
    pub primary_subtle: Color32,
    pub on_primary: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_hint: Color32,
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub border: Color32,
    pub border_active: Color32,
    pub sidebar_bg: Color32,
    pub sidebar_active: Color32,
    pub mini_player_bg: Color32,
    pub preview: [Color32; 3],
}

impl AppThemeData {
    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        visuals.panel_fill = self.background;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.background;
        visuals.faint_bg_color = self.surface;
        visuals.window_rounding = Rounding::same(14.0);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.menu_rounding = Rounding::same(10.0);
        visuals.slider_trailing_fill = true;

        // Crisp high-contrast selection for dropdowns, text fields, and selectable_labels
        visuals.selection.bg_fill = self.primary;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.on_primary);
        visuals.hyperlink_color = self.primary_light;
        visuals.override_text_color = Some(self.text_primary);

        let r6 = Rounding::same(6.0);

        visuals.widgets.noninteractive.bg_fill = self.surface_variant;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
        visuals.widgets.noninteractive.rounding = r6;

        visuals.widgets.inactive.bg_fill = self.surface_variant;
        visuals.widgets.inactive.weak_bg_fill = self.surface_variant;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.rounding = r6;

        visuals.widgets.hovered.bg_fill = self.card_hover;
        visuals.widgets.hovered.weak_bg_fill = self.card_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border_active);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.hovered.rounding = r6;

        // Open ComboBox & Popup Menus now properly match the active theme!
        visuals.widgets.open.bg_fill = self.card_hover;
        visuals.widgets.open.weak_bg_fill = self.card_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, self.primary);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.open.rounding = r6;

        visuals.widgets.active.bg_fill = self.primary;
        visuals.widgets.active.weak_bg_fill = self.primary;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.primary_light);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.on_primary);
        visuals.widgets.active.rounding = r6;

        ctx.set_visuals(visuals);
        // Enforce uniform 30px desktop control height across all ComboBoxes, buttons, and inputs
        ctx.style_mut(|s| {
            s.spacing.interact_size.y = 30.0;
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.combo_height = 240.0;
        });
    }
}

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((r as u16 * a as u16) / 255) as u8,
        ((g as u16 * a as u16) / 255) as u8,
        ((b as u16 * a as u16) / 255) as u8,
        a,
    )
}

pub const CLIP_COLOR_PRESETS: [u32; 12] = [
    0x785D2B, // Gold bronze
    0x4B3D8E, // Deep indigo
    0x1B6B6B, // Teal
    0x8C3D5E, // Rose
    0x275B8C, // Ocean blue
    0x8C423B, // Terracotta
    0x1E4735, // Forest
    0x3D1E47, // Plum
    0x47441E, // Olive
    0x1E2A47, // Navy
    0x472A1E, // Rust
    0x2A471E, // Moss
];
