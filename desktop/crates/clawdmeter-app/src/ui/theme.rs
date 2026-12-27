//! Design tokens. The neutrals are the desktop's own, quiet greys in the
//! family of the Claude desktop app; the accent and the usage colours are
//! the device's (`THEME_*` in `firmware/src/theme.h`). Clawd orange is for
//! Clawd and primary actions only. Light and dark follow the OS appearance.

use std::sync::RwLock;

use clawdmeter_core::config::{ColorToken, DeviceTheme};
use clawdmeter_core::platform::Appearance;
use clawdmeter_core::Settings;
use gpui::{rgb, Rgba, WindowAppearance};

/// Display face (Tiempos Text).
pub const FONT_DISPLAY: &str = "Tiempos Text";
/// Body face (Styrene B).
pub const FONT_BODY: &str = "Styrene B";
/// Data face (DejaVu Sans Mono).
pub const FONT_MONO: &str = "DejaVu Sans Mono";

/// Radius for inputs.
pub const R_S: f32 = 6.0;
/// Radius for buttons and list rows (sidebar items).
pub const R_ITEM: f32 = 8.0;
/// Radius for panels (the device's zone radius).
pub const R_M: f32 = 12.0;
/// Pill radius.
pub const R_PILL: f32 = 999.0;

/// The custom device palette's accent, green and red (0xRRGGBB), while
/// `theme = custom`: the window and the tray panel draw their accent and
/// usage colours in them, so the app matches the board. `None` for the
/// presets and the OS-following themes, which keep the app's own colours.
static DEVICE_COLORS: RwLock<Option<[u32; 3]>> = RwLock::new(None);

/// Bumped whenever the followed colours change (a panel built once, like the
/// macOS menu-bar one, redraws on a new value).
static STYLE_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The current style version, see [`follow_settings`].
pub fn style_version() -> u64 {
    STYLE_VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Follow `settings`' custom palette (or stop following it). Called where
/// the process re-reads the config: the tray's 5 s read and the window's.
/// True when the colours changed, so a window should redraw.
pub fn follow_settings(settings: &Settings) -> bool {
    let p = settings.colors(Appearance::Dark);
    let custom = matches!(settings.theme, DeviceTheme::Custom);
    let colors = custom.then(|| [p.get(ColorToken::Accent), p.get(ColorToken::Green), p.get(ColorToken::Red)]);
    let clawd_changed = crate::art::set_clawd_color(custom.then(|| p.get(ColorToken::Clawd)));
    let changed = match DEVICE_COLORS.write() {
        Ok(mut w) if *w != colors => {
            *w = colors;
            true
        }
        _ => clawd_changed,
    } || clawd_changed;
    if changed {
        STYLE_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    changed
}

/// Resolved colour tokens.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// Sidebar, title bar and inset wells (logs, diffs).
    pub bg: Rgba,
    /// The page background.
    pub surface: Rgba,
    /// Cards.
    pub panel: Rgba,
    /// Row hover.
    pub hover: Rgba,
    /// Selected row, quiet button fill.
    pub selected: Rgba,
    /// Hairlines.
    pub line: Rgba,
    /// Bar and switch tracks.
    pub track: Rgba,
    /// Body text.
    pub text: Rgba,
    /// Secondary text, icons.
    pub dim: Rgba,
    /// Tertiary text (help, captions).
    pub mute: Rgba,
    /// `--accent`: THEME_ACCENT, Clawd and primary actions.
    pub accent: Rgba,
    /// `--accent-ink`: text on accent.
    pub accent_ink: Rgba,
    /// `--ok`: THEME_GREEN.
    pub ok: Rgba,
    /// `--warn`: desktop amber (the firmware's THEME_AMBER is the accent).
    pub warn: Rgba,
    /// `--bad`: THEME_RED family.
    pub bad: Rgba,
    /// `--focus`.
    pub focus: Rgba,
    /// Dark appearance.
    pub dark: bool,
}

impl Theme {
    /// The dark tokens.
    pub fn dark() -> Self {
        Theme {
            bg: rgb(0x111111),
            surface: rgb(0x171717),
            panel: rgb(0x1f1f1f),
            hover: rgb(0x232323),
            selected: rgb(0x2e2e2e),
            line: rgb(0x2a2a2a),
            track: rgb(0x2c2c2c),
            text: rgb(0xececec),
            dim: rgb(0xb4b4b4),
            mute: rgb(0x8a8a8a),
            accent: rgb(0xd97757),
            accent_ink: rgb(0x141413),
            ok: rgb(0x788c5d),
            warn: rgb(0xd4a24c),
            bad: rgb(0xd4553f),
            focus: rgb(0xe8a48b),
            dark: true,
        }
        .with_device_colors()
    }

    /// The light tokens.
    pub fn light() -> Self {
        Theme {
            bg: rgb(0xf4f4f3),
            surface: rgb(0xfcfcfc),
            panel: rgb(0xf2f2f1),
            hover: rgb(0xe9e9e8),
            selected: rgb(0xe1e1df),
            line: rgb(0xe3e3e1),
            track: rgb(0xe4e4e2),
            text: rgb(0x1a1a1a),
            dim: rgb(0x525252),
            mute: rgb(0x737373),
            accent: rgb(0xc6613f),
            accent_ink: rgb(0xffffff),
            ok: rgb(0x5f7348),
            warn: rgb(0xa87a1f),
            bad: rgb(0xb33a26),
            focus: rgb(0xc6613f),
            dark: false,
        }
        .with_device_colors()
    }

    /// The custom device palette's accent, green and red over these tokens.
    fn with_device_colors(mut self) -> Self {
        if let Some([accent, ok, bad]) = DEVICE_COLORS.read().ok().and_then(|c| *c) {
            self.accent = rgb(accent);
            self.focus = rgb(accent);
            self.ok = rgb(ok);
            self.bad = rgb(bad);
        }
        self
    }

    /// Follow the window's appearance.
    pub fn for_appearance(a: WindowAppearance) -> Self {
        match a {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Theme::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Theme::dark(),
        }
    }
}
