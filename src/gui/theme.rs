//! 界面配色主题（浅色 / 深色）。

use gpui_kit::{Rgba, rgb};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) bg: u32,
    pub(super) panel_bg: u32,
    pub(super) ink: u32,
    pub(super) muted: u32,
    pub(super) line: u32,
    pub(super) accent: u32,
    pub(super) chip_bg: u32,
    pub(super) chip_fg: u32,
    pub(super) card_bg: u32,
    pub(super) control_hover: u32,
    pub(super) control_active: u32,
    pub(super) bar_track: u32,
    pub(super) danger: u32,
    pub(super) success: u32,
    pub(super) wood: u32,
    pub(super) fire: u32,
    pub(super) earth: u32,
    pub(super) metal: u32,
    pub(super) water: u32,
}

impl Palette {
    pub(super) const LIGHT: Self = Self {
        bg: 0xf4efe4,
        panel_bg: 0xfffdf8,
        ink: 0x2f2a24,
        muted: 0x7c705f,
        line: 0xe3d7c2,
        accent: 0x8c3b2e,
        chip_bg: 0xf3e2dc,
        chip_fg: 0x6f2e23,
        card_bg: 0xfffaf0,
        control_hover: 0xe9ddc9,
        control_active: 0xd9c9b0,
        bar_track: 0xefe7d8,
        danger: 0xc0392b,
        success: 0x2e7d4f,
        wood: 0x2e7d4f,
        fire: 0xc0392b,
        earth: 0x9a7226,
        metal: 0x666a78,
        water: 0x2b5f8a,
    };

    pub(super) const DARK: Self = Self {
        bg: 0x1b1a18,
        panel_bg: 0x24221f,
        ink: 0xe9e2d6,
        muted: 0xa79c8c,
        line: 0x3a3631,
        accent: 0xd68c6f,
        chip_bg: 0x3a2b26,
        chip_fg: 0xe8b9aa,
        card_bg: 0x2a2723,
        control_hover: 0x34302b,
        control_active: 0x423d36,
        bar_track: 0x3a3631,
        danger: 0xe06c5e,
        success: 0x7fbf9a,
        wood: 0x6fbf8b,
        fire: 0xe06c5e,
        earth: 0xc9a14a,
        metal: 0x9aa0b3,
        water: 0x6fa3d6,
    };

    pub(super) fn wx(self, wx: &str) -> Rgba {
        match wx {
            "木" => rgb(self.wood),
            "火" => rgb(self.fire),
            "土" => rgb(self.earth),
            "金" => rgb(self.metal),
            _ => rgb(self.water),
        }
    }
}
