// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! Display settings: histogram, the QUICK key, the external monitor, text size, cursors, waveform windows, density,
//! grid, the measurement strip and persistence. A new display setting goes here.

/// Waveform histogram: off, vertical (voltage distribution of the whole screen), horizontal (time distribution in a
/// band of +-0.5 div around the trigger level).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hist {
    Off,
    Vertical,
    Horizontal,
}

/// What the QUICK key (and the Quick button of the top bar) does; set in Utility > Quick key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quick {
    /// PPM of the screen in /tmp (the behaviour before the setting existed)
    Screenshot,
    /// PNG in the storage directory (Storage > Save screenshot)
    SavePng,
    SaveSetup,
    SaveCsv,
    Autoset,
    Single,
    RunStop,
    Clear,
    /// the next of Display > Views (ui/views.rs)
    NextView,
}

pub const QUICKS: [Quick; 9] = [
    Quick::Screenshot,
    Quick::SavePng,
    Quick::SaveSetup,
    Quick::SaveCsv,
    Quick::Autoset,
    Quick::Single,
    Quick::RunStop,
    Quick::Clear,
    Quick::NextView,
];

impl Quick {
    /// Name in the Utility menu and its picker.
    pub fn name(self) -> &'static str {
        match self {
            Quick::Screenshot => "Screenshot",
            Quick::SavePng => "Save PNG",
            Quick::SaveSetup => "Save setup",
            Quick::SaveCsv => "Save CSV",
            Quick::Autoset => "Autoset",
            Quick::Single => "Single",
            Quick::RunStop => "Run/Stop",
            Quick::Clear => "Clear",
            Quick::NextView => "Next view",
        }
    }

    /// Label of the Quick button in the top bar.
    pub fn short(self) -> &'static str {
        match self {
            Quick::Screenshot => "Snap",
            Quick::SavePng => "PNG",
            Quick::SaveSetup => "Setup",
            Quick::SaveCsv => "CSV",
            Quick::Autoset => "Auto",
            Quick::Single => "Single",
            Quick::RunStop => "Run/Stop",
            Quick::Clear => "Clear",
            Quick::NextView => "View",
        }
    }
}

/// Display > Layout. Default: the stock OOS top bar and cards. Minimal: the compact OOS-plus bars. Studio: the compact
/// bars with a source chip per channel, stacked lanes and pinned measurement badges (`ui/studio.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    Default,
    Minimal,
    Studio,
}

/// The layouts a person can choose. Minimal is gone from the menu: a stored `minimal` opens as Studio.
pub const LAYOUTS: [Layout; 2] = [Layout::Default, Layout::Studio];

/// What a row of the decoder results is (the Events pane).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EvView {
    /// one row per message
    #[default]
    Messages,
    /// one row per field
    Fields,
    /// one row per line of a character stream (UART shown as ASCII); messages for every other decoder
    Lines,
}

pub const EV_VIEWS: [EvView; 3] = [EvView::Messages, EvView::Fields, EvView::Lines];

impl EvView {
    /// The name on the pane and in the setup file (lower case there).
    pub fn name(self) -> &'static str {
        match self {
            EvView::Messages => "Messages",
            EvView::Fields => "Fields",
            EvView::Lines => "Lines",
        }
    }

    /// The keyword of `:DECode:EVENts:VIEW`.
    pub fn scpi(self) -> &'static str {
        match self {
            EvView::Messages => "MESSages",
            EvView::Fields => "FIELds",
            EvView::Lines => "LINes",
        }
    }

    /// A setup value, `messages`, `fields` or `lines`.
    pub fn parse(s: &str) -> Option<EvView> {
        EV_VIEWS.into_iter().find(|v| v.name().eq_ignore_ascii_case(s))
    }
}

impl Layout {
    /// The name in the menu and in the setup file (lower case there).
    pub fn name(self) -> &'static str {
        match self {
            Layout::Default => "Default",
            Layout::Minimal => "Minimal",
            Layout::Studio => "Studio",
        }
    }

    /// A setup value, `default` or `studio`; `minimal` (a layout that is gone) opens as Studio.
    pub fn parse(s: &str) -> Option<Layout> {
        if s.eq_ignore_ascii_case("minimal") {
            return Some(Layout::Studio);
        }
        LAYOUTS.into_iter().find(|l| l.name().eq_ignore_ascii_case(s))
    }
}

/// What an HDMI monitor shows. Mirror: the panel picture, scaled. Waveform: a settings line and the waveform area,
/// scaled. Layout: the whole screen laid out again at the monitor's size, sharp, with the traces stretched; it costs a
/// second render per monitor frame (about 5 to 10 ms on the unit at 1920 x 1080), so the panel may get fewer frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HdmiMode {
    Mirror,
    #[default]
    Waveform,
    Layout,
}

pub const HDMI_MODES: [HdmiMode; 3] = [HdmiMode::Mirror, HdmiMode::Waveform, HdmiMode::Layout];

/// Display > Dots: Off joins the samples with lines, On draws a dot per sample, Auto lines with the samples marked over
/// them once they lie `MARK_SPACING_PX` apart (the sparse, interpolated time bases), and dots in XY. The idea of Auto
/// comes from fumingcaps' fork (0.2.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dots {
    Off,
    On,
    #[default]
    Auto,
}

pub const DOTS: [Dots; 3] = [Dots::Off, Dots::On, Dots::Auto];

/// Auto marks the samples from this many pixels apart on the screen; closer marks make a dotted band over the line.
pub const MARK_SPACING_PX: f64 = 8.0;

impl From<bool> for Dots {
    /// The switch of before Auto: on is On, off is Off.
    fn from(on: bool) -> Dots {
        if on {
            Dots::On
        } else {
            Dots::Off
        }
    }
}

impl Dots {
    /// Whether the traces of the time domain are drawn as dots (only On: Auto draws lines there).
    pub fn yt(self) -> bool {
        self == Dots::On
    }

    /// Whether XY draws dots (On and Auto) or joins its points (Off).
    pub fn xy(self) -> bool {
        self != Dots::Off
    }

    /// Whether the samples of a line `x_per_sample` pixels apart are marked over it (Auto, sparse).
    pub fn marks(self, x_per_sample: f64) -> bool {
        self == Dots::Auto && x_per_sample >= MARK_SPACING_PX
    }
}

/// Size of the text on the screen (Display > Text size): Normal is the original look, Large and Larger use fonts 2 and
/// 4 px bigger with the rows, cards and dialogs grown to match. A preference: Default keeps it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TextSize {
    #[default]
    Normal,
    Large,
    Larger,
}

pub const TEXT_SIZES: [TextSize; 3] = [TextSize::Normal, TextSize::Large, TextSize::Larger];

impl TextSize {
    pub fn name(self) -> &'static str {
        match self {
            TextSize::Normal => "Normal",
            TextSize::Large => "Large",
            TextSize::Larger => "Larger",
        }
    }

    /// 0, 1, 2: the font set and the layout metrics.
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorMode {
    Off,
    Time,
    Volt,
    /// time cursors that read the active channel where they stand
    Track,
    /// time and voltage cursors at once
    Xy,
}

/// What the time cursors do when they are dropped (and what the Snap row does): go to the nearest crossing of the
/// source's mid-level, of the edge direction given, or stay where they were put.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorSnap {
    Off,
    Rising,
    Falling,
    Either,
}

impl CursorSnap {
    pub const ALL: [CursorSnap; 4] = [CursorSnap::Off, CursorSnap::Rising, CursorSnap::Falling, CursorSnap::Either];
}

/// How the plot is split into waveform windows. One: a single plot (Overlay or Stacked traces). Quad: the Windows
/// arrangement, four separate waveform views numbered 1 to 4, each source standing in one of them. An older setup that
/// held two windows (`Cols`, `Rows`) reads as Quad.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WinLayout {
    #[default]
    One,
    /// two by two
    Quad,
}

impl WinLayout {
    pub const ALL: [WinLayout; 2] = [WinLayout::One, WinLayout::Quad];

    pub fn count(self) -> usize {
        match self {
            WinLayout::One => 1,
            WinLayout::Quad => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WinLayout::One => "One",
            WinLayout::Quad => "Four",
        }
    }
}

/// How much of the 1024×600 picture the plot takes. The same two apply to the panel and to a scaled window of it,
/// and to the waveform on the external display. (Older setups also knew Split and Four; they read as Scope, the
/// windows and the lower pane are chosen on their own now.)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Density {
    /// top bar, plot, measurement strip, cards
    #[default]
    Scope,
    /// plot and measurement strip
    Full,
}

impl Density {
    pub const ALL: [Density; 2] = [Density::Scope, Density::Full];

    /// The name of the density, for the Windows page and messages.
    pub fn label(self) -> &'static str {
        match self {
            Density::Scope => "Scope",
            Density::Full => "Full",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grid {
    Full,
    Light,
    None,
}

/// Where the measurement strip is drawn: below the graticule, on a side, above it, or not at all (Hidden). The one
/// setting behind Measure > Dock, Display > Windows > Strip and the card's context menu; the setup key is `strip`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StripDock {
    Below,
    Left,
    Right,
    Above,
    Hidden,
}

impl StripDock {
    pub const ALL: [StripDock; 5] = [StripDock::Below, StripDock::Left, StripDock::Right, StripDock::Above, StripDock::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            StripDock::Below => "Below plot",
            StripDock::Left => "Left",
            StripDock::Right => "Right",
            StripDock::Above => "Above plot",
            StripDock::Hidden => "Hidden",
        }
    }
}

/// Persistence: name, seconds (0 = minimum, <0 = infinite).
pub const PERSIST: [(&str, f32); 7] =
    [("Min", 0.0), ("100 ms", 0.1), ("500 ms", 0.5), ("1 s", 1.0), ("5 s", 5.0), ("10 s", 10.0), ("Infinite", -1.0)];

#[cfg(test)]
mod dots_tests {
    use super::*;

    // Break it catches: Auto drawing dots in the time domain, marks at the dense time bases (a dotted band over the
    // line), lines in XY with Auto, the switch of before (true / false) loading as another choice, or a default other
    // than Auto
    #[test]
    fn auto_draws_lines_marks_sparse_samples_and_dots_in_xy() {
        for (mode, yt, xy) in [(Dots::Off, false, false), (Dots::On, true, true), (Dots::Auto, false, true)] {
            assert_eq!((mode.yt(), mode.xy()), (yt, xy), "{:?}", mode);
        }
        for (px, marks) in [(0.01, false), (4.0, false), (7.99, false), (MARK_SPACING_PX, true), (50.0, true)] {
            assert_eq!(Dots::Auto.marks(px), marks, "{} px", px);
            assert!(!Dots::On.marks(px) && !Dots::Off.marks(px));
        }
        assert_eq!((Dots::from(true), Dots::from(false), Dots::default()), (Dots::On, Dots::Off, Dots::Auto));
        // a fresh set-up draws Auto, as the fork's release 0.2.2 (*RST and Default restore it, scpi::tests)
        assert_eq!(crate::model::Model::default().dots, Dots::Auto);
    }
}
