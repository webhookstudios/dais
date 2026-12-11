//! Dais's own designs: background art for the built-in themes. A theme alone is colors, fonts
//! and effects; a design adds the shapes and backgrounds its slide master and title and section
//! layouts carry, so a new deck looks finished before anything is typed.
//!
//! Every piece is our own: plain preset shapes in the theme's colors, sized on a 960 × 540 grid
//! and scaled to the slide. Art shapes are named `Design art …` and marked decorative, so screen
//! readers skip them and re-applying a design replaces them.

use dais_color::{ColorTransform, SchemeSlot};

use crate::style::{ColorRef, Fill, Gradient, GradientShape, GradientStop, Line};
use crate::{Background, Geom, LayoutType, Master, Shape, ShapeId, Size, Xfrm};

/// Prefix of every art shape's name.
pub const ART: &str = "Design art";

/// A colour for art: a theme slot (follows colour variants) or a fixed colour, with opacity.
#[derive(Clone, Copy)]
enum Ink {
    Slot(SchemeSlot, i32),
    Hex(&'static str, i32),
}

impl Ink {
    fn color(self) -> ColorRef {
        match self {
            Ink::Slot(s, a) => ColorRef::scheme(s).with(ColorTransform::Alpha(a * 1000)),
            Ink::Hex(h, a) => ColorRef::rgb(dais_color::Rgba::from_hex(h).unwrap_or(dais_color::Rgba::BLACK)).with(ColorTransform::Alpha(a * 1000)),
        }
    }
}

use Ink::{Hex, Slot};
use SchemeSlot::{Accent1 as A1, Accent2 as A2, Accent3 as A3, Accent4 as A4, Dk1, Dk2, Lt1, Lt2};

/// One art shape on the 960 × 540 grid.
#[derive(Clone, Copy)]
struct Art {
    preset: &'static str,
    rect: [f64; 4],
    rot: f64,
    ink: Ink,
    /// A second colour: the shape is a linear gradient from `ink` to it.
    to: Option<Ink>,
    /// Outline instead of fill.
    outline: Option<f64>,
}

const fn art(preset: &'static str, rect: [f64; 4], ink: Ink) -> Art {
    Art { preset, rect, rot: 0.0, ink, to: None, outline: None }
}
const fn turned(preset: &'static str, rect: [f64; 4], rot: f64, ink: Ink) -> Art {
    Art { preset, rect, rot, ink, to: None, outline: None }
}
const fn fade(preset: &'static str, rect: [f64; 4], ink: Ink, to: Ink) -> Art {
    Art { preset, rect, rot: 0.0, ink, to: Some(to), outline: None }
}
const fn ring(rect: [f64; 4], ink: Ink, width: f64) -> Art {
    Art { preset: "ellipse", rect, rot: 0.0, ink, to: None, outline: Some(width) }
}
const fn frame(preset: &'static str, rect: [f64; 4], ink: Ink, width: f64) -> Art {
    Art { preset, rect, rot: 0.0, ink, to: None, outline: Some(width) }
}

/// Where a design puts things.
struct Design {
    name: &'static str,
    /// Slide background (None: the theme's light background).
    background: Option<Ink>,
    /// Art on every slide (the master).
    master: &'static [Art],
    /// The title slide: its background, whether its text is light, and its art. The master's art
    /// is hidden there.
    title_background: Option<Ink>,
    title_light: bool,
    title: &'static [Art],
    /// Section headers, likewise.
    section_background: Option<Ink>,
    section_light: bool,
    section: &'static [Art],
}

const DESIGNS: &[Design] = &[
    Design {
        name: "Sedge",
        background: None,
        master: &[art("rect", [0.0, 0.0, 14.0, 540.0], Slot(A1, 100)), art("rect", [60.0, 134.0, 96.0, 4.0], Slot(A2, 100))],
        title_background: Some(Slot(A1, 100)),
        title_light: true,
        title: &[
            art("rect", [0.0, 470.0, 960.0, 70.0], Slot(Dk2, 100)),
            ring([780.0, -120.0, 320.0, 320.0], Slot(Lt1, 22), 2.0),
            ring([820.0, -80.0, 240.0, 240.0], Slot(A2, 60), 2.0),
        ],
        section_background: Some(Slot(Dk2, 100)),
        section_light: true,
        section: &[art("rect", [60.0, 232.0, 96.0, 5.0], Slot(A2, 100))],
    },
    Design {
        name: "Boardroom",
        background: None,
        master: &[art("rect", [0.0, 0.0, 960.0, 8.0], Slot(Dk2, 100)), art("rect", [60.0, 136.0, 840.0, 1.5], Slot(Dk2, 40))],
        title_background: Some(Slot(Dk2, 100)),
        title_light: true,
        title: &[
            turned("rtTriangle", [560.0, 140.0, 400.0, 400.0], 270.0, Slot(Lt1, 8)),
            art("rect", [0.0, 520.0, 960.0, 20.0], Slot(A1, 100)),
            art("rect", [120.0, 280.0, 720.0, 2.0], Slot(A1, 100)),
        ],
        section_background: Some(Slot(Lt2, 100)),
        section_light: false,
        section: &[art("rect", [0.0, 0.0, 24.0, 540.0], Slot(Dk2, 100))],
    },
    Design {
        name: "Ledger",
        background: Some(Hex("FBF8F1", 100)),
        master: &[art("rect", [0.0, 512.0, 960.0, 28.0], Slot(Dk1, 100)), art("rect", [0.0, 508.0, 960.0, 4.0], Slot(A1, 100))],
        title_background: Some(Hex("FBF8F1", 100)),
        title_light: false,
        title: &[
            art("rect", [0.0, 0.0, 960.0, 64.0], Slot(Dk1, 100)),
            art("rect", [0.0, 64.0, 960.0, 6.0], Slot(A1, 100)),
            art("rect", [120.0, 470.0, 720.0, 1.0], Slot(Dk1, 40)),
            art("rect", [0.0, 512.0, 960.0, 28.0], Slot(Dk1, 100)),
        ],
        section_background: Some(Slot(Dk1, 100)),
        section_light: true,
        section: &[art("rect", [60.0, 232.0, 840.0, 3.0], Slot(A1, 100))],
    },
    Design {
        name: "Archive",
        background: Some(Hex("E8DFCF", 100)),
        master: &[
            art("rect", [0.0, 0.0, 960.0, 14.0], Hex("2B2A28", 100)),
            art("rect", [0.0, 526.0, 960.0, 14.0], Hex("2B2A28", 100)),
            art("rect", [0.0, 0.0, 14.0, 540.0], Hex("2B2A28", 100)),
            art("rect", [946.0, 0.0, 14.0, 540.0], Hex("2B2A28", 100)),
            frame("rect", [32.0, 30.0, 896.0, 480.0], Hex("2B2A28", 70), 1.2),
            frame("rect", [38.0, 36.0, 884.0, 468.0], Hex("2B2A28", 45), 0.6),
            art("diamond", [26.0, 24.0, 12.0, 12.0], Hex("2B2A28", 100)),
            art("diamond", [922.0, 24.0, 12.0, 12.0], Hex("2B2A28", 100)),
            art("diamond", [26.0, 504.0, 12.0, 12.0], Hex("2B2A28", 100)),
            art("diamond", [922.0, 504.0, 12.0, 12.0], Hex("2B2A28", 100)),
        ],
        title_background: Some(Hex("E8DFCF", 100)),
        title_light: false,
        title: &[
            art("rect", [0.0, 0.0, 960.0, 14.0], Hex("2B2A28", 100)),
            art("rect", [0.0, 526.0, 960.0, 14.0], Hex("2B2A28", 100)),
            art("rect", [0.0, 0.0, 14.0, 540.0], Hex("2B2A28", 100)),
            art("rect", [946.0, 0.0, 14.0, 540.0], Hex("2B2A28", 100)),
            frame("rect", [32.0, 30.0, 896.0, 480.0], Hex("2B2A28", 70), 1.2),
            frame("rect", [38.0, 36.0, 884.0, 468.0], Hex("2B2A28", 45), 0.6),
            art("rect", [300.0, 104.0, 160.0, 1.2], Slot(A1, 100)),
            art("diamond", [472.0, 98.0, 16.0, 14.0], Slot(A1, 100)),
            art("rect", [500.0, 104.0, 160.0, 1.2], Slot(A1, 100)),
            art("rect", [300.0, 470.0, 360.0, 1.2], Hex("2B2A28", 60)),
        ],
        section_background: Some(Hex("2B2A28", 100)),
        section_light: true,
        section: &[
            frame("rect", [32.0, 30.0, 896.0, 480.0], Hex("E8DFCF", 60), 1.2),
            frame("rect", [38.0, 36.0, 884.0, 468.0], Hex("E8DFCF", 35), 0.6),
            art("rect", [60.0, 232.0, 120.0, 3.0], Slot(A3, 100)),
        ],
    },
    Design {
        name: "Summit",
        background: None,
        master: &[fade("ellipse", [700.0, -260.0, 520.0, 520.0], Slot(A1, 30), Slot(A1, 0)), art("rect", [60.0, 134.0, 60.0, 3.0], Slot(A1, 100))],
        title_background: None,
        title_light: false,
        title: &[
            fade("ellipse", [520.0, -200.0, 720.0, 720.0], Slot(A1, 40), Slot(A1, 0)),
            fade("ellipse", [-260.0, 260.0, 560.0, 560.0], Slot(A2, 30), Slot(A2, 0)),
            turned("triangle", [600.0, 300.0, 420.0, 240.0], 0.0, Slot(Dk2, 100)),
            turned("triangle", [760.0, 360.0, 300.0, 180.0], 0.0, Slot(A1, 45)),
        ],
        section_background: None,
        section_light: false,
        section: &[fade("ellipse", [-200.0, -200.0, 600.0, 600.0], Slot(A1, 35), Slot(A1, 0))],
    },
    Design {
        name: "Chalkboard",
        background: None,
        master: &[
            art("rect", [0.0, 520.0, 960.0, 20.0], Hex("6B4A2E", 100)),
            art("roundRect", [640.0, 512.0, 46.0, 8.0], Slot(A2, 100)),
            art("roundRect", [700.0, 513.0, 38.0, 7.0], Slot(A1, 100)),
            art("roundRect", [752.0, 512.0, 52.0, 8.0], Slot(A3, 100)),
            art("roundRect", [818.0, 513.0, 30.0, 7.0], Slot(Dk1, 100)),
        ],
        title_background: None,
        title_light: false,
        title: &[
            art("rect", [0.0, 0.0, 960.0, 18.0], Hex("6B4A2E", 100)),
            art("rect", [0.0, 520.0, 960.0, 20.0], Hex("6B4A2E", 100)),
            ring([90.0, 70.0, 150.0, 150.0], Slot(Dk1, 25), 2.5),
            turned("star5", [780.0, 380.0, 70.0, 70.0], 12.0, Slot(A2, 80)),
            art("roundRect", [640.0, 512.0, 46.0, 8.0], Slot(A2, 100)),
            art("roundRect", [700.0, 513.0, 38.0, 7.0], Slot(A1, 100)),
        ],
        section_background: None,
        section_light: false,
        section: &[art("rect", [0.0, 520.0, 960.0, 20.0], Hex("6B4A2E", 100)), art("rect", [60.0, 232.0, 300.0, 3.0], Slot(A2, 100))],
    },
    Design {
        name: "Easel",
        background: Some(Hex("D9DFE7", 100)),
        master: &[
            art("rect", [26.0, 16.0, 908.0, 470.0], Hex("FBFCFD", 100)),
            frame("rect", [26.0, 16.0, 908.0, 470.0], Hex("3A3F47", 100), 7.0),
            art("rect", [0.0, 492.0, 960.0, 48.0], Hex("C29A6B", 100)),
            art("rect", [0.0, 492.0, 960.0, 5.0], Hex("94704A", 100)),
            art("roundRect", [600.0, 480.0, 72.0, 12.0], Slot(A1, 100)),
            art("roundRect", [682.0, 481.0, 58.0, 11.0], Slot(A2, 100)),
            art("rect", [766.0, 474.0, 62.0, 18.0], Hex("4A4F57", 100)),
            art("rect", [766.0, 474.0, 62.0, 6.0], Hex("EFE4CF", 100)),
        ],
        title_background: Some(Hex("D9DFE7", 100)),
        title_light: false,
        title: &[
            art("rect", [26.0, 16.0, 908.0, 470.0], Hex("FBFCFD", 100)),
            frame("rect", [26.0, 16.0, 908.0, 470.0], Hex("3A3F47", 100), 7.0),
            art("rect", [0.0, 492.0, 960.0, 48.0], Hex("C29A6B", 100)),
            art("rect", [0.0, 492.0, 960.0, 5.0], Hex("94704A", 100)),
            turned("rect", [770.0, 46.0, 104.0, 96.0], 5.0, Slot(A4, 90)),
            turned("rect", [796.0, 38.0, 54.0, 16.0], 5.0, Hex("FFFFFF", 70)),
            art("ellipse", [70.0, 46.0, 18.0, 18.0], Slot(A2, 100)),
            art("ellipse", [100.0, 46.0, 18.0, 18.0], Slot(A1, 100)),
            art("roundRect", [600.0, 480.0, 72.0, 12.0], Slot(A1, 100)),
            art("roundRect", [682.0, 481.0, 58.0, 11.0], Slot(A2, 100)),
            art("rect", [766.0, 474.0, 62.0, 18.0], Hex("4A4F57", 100)),
            art("rect", [766.0, 474.0, 62.0, 6.0], Hex("EFE4CF", 100)),
        ],
        section_background: Some(Hex("D9DFE7", 100)),
        section_light: true,
        section: &[
            art("rect", [26.0, 16.0, 908.0, 470.0], Slot(A1, 100)),
            frame("rect", [26.0, 16.0, 908.0, 470.0], Hex("3A3F47", 100), 7.0),
            art("rect", [0.0, 492.0, 960.0, 48.0], Hex("C29A6B", 100)),
            art("rect", [0.0, 492.0, 960.0, 5.0], Hex("94704A", 100)),
            turned("rect", [780.0, 60.0, 90.0, 84.0], -4.0, Slot(A4, 90)),
        ],
    },
    Design {
        name: "Homeroom",
        background: Some(Hex("34437E", 100)),
        master: &[
            art("wave", [-60.0, 400.0, 1080.0, 180.0], Hex("3F5192", 100)),
            art("wave", [-60.0, -70.0, 1080.0, 150.0], Hex("3F5192", 100)),
            art("card", [38.0, 22.0, 884.0, 496.0], Hex("F3F4F9", 100)),
            turned("star5", [12.0, 70.0, 14.0, 14.0], 10.0, Hex("FFFFFF", 70)),
            turned("star5", [928.0, 140.0, 16.0, 16.0], -8.0, Hex("FFFFFF", 70)),
            art("plus", [13.0, 430.0, 12.0, 12.0], Hex("FFFFFF", 55)),
            art("ellipse", [930.0, 440.0, 12.0, 12.0], Slot(A1, 100)),
            art("ellipse", [15.0, 250.0, 9.0, 9.0], Slot(A3, 100)),
        ],
        title_background: Some(Hex("34437E", 100)),
        title_light: true,
        title: &[
            art("wave", [-60.0, 380.0, 1080.0, 220.0], Hex("3F5192", 100)),
            art("wave", [-60.0, -90.0, 1080.0, 190.0], Hex("2C3A6E", 100)),
            art("ellipse", [730.0, 70.0, 150.0, 150.0], Slot(A3, 100)),
            turned("ellipse", [690.0, 126.0, 230.0, 40.0], -14.0, Hex("FFFFFF", 80)),
            art("ellipse", [714.0, 52.0, 40.0, 40.0], Slot(A1, 100)),
            turned("star5", [70.0, 60.0, 26.0, 26.0], 12.0, Hex("FFFFFF", 80)),
            turned("star5", [200.0, 430.0, 18.0, 18.0], -6.0, Hex("FFFFFF", 70)),
            turned("star5", [860.0, 400.0, 22.0, 22.0], 20.0, Hex("FFFFFF", 70)),
            art("plus", [70.0, 380.0, 20.0, 20.0], Slot(A2, 100)),
            art("ellipse", [600.0, 460.0, 14.0, 14.0], Slot(A4, 100)),
            art("ellipse", [90.0, 200.0, 12.0, 12.0], Slot(A1, 100)),
        ],
        section_background: Some(Hex("34437E", 100)),
        section_light: true,
        section: &[
            art("wave", [-60.0, 400.0, 1080.0, 180.0], Hex("3F5192", 100)),
            art("ellipse", [760.0, 150.0, 220.0, 220.0], Slot(A2, 100)),
            turned("star5", [720.0, 120.0, 26.0, 26.0], 12.0, Hex("FFFFFF", 80)),
            art("plus", [900.0, 420.0, 18.0, 18.0], Slot(A3, 100)),
        ],
    },
    Design {
        name: "Crayon Box",
        background: None,
        master: &[
            art("ellipse", [880.0, -40.0, 120.0, 120.0], Slot(A1, 100)),
            art("ellipse", [915.0, 70.0, 54.0, 54.0], Slot(A3, 100)),
            art("ellipse", [-30.0, 490.0, 90.0, 90.0], Slot(A2, 100)),
        ],
        title_background: None,
        title_light: false,
        title: &[
            art("ellipse", [-90.0, -90.0, 280.0, 280.0], Slot(A1, 100)),
            art("ellipse", [150.0, 40.0, 70.0, 70.0], Slot(A4, 100)),
            art("ellipse", [770.0, 360.0, 260.0, 260.0], Slot(A2, 100)),
            art("ellipse", [720.0, 330.0, 60.0, 60.0], Slot(A3, 100)),
            turned("star5", [830.0, 50.0, 60.0, 60.0], 15.0, Slot(A4, 100)),
            art("wave", [260.0, 440.0, 260.0, 40.0], Slot(A3, 100)),
        ],
        section_background: Some(Slot(A1, 100)),
        section_light: true,
        section: &[art("ellipse", [760.0, 300.0, 300.0, 300.0], Slot(Lt1, 18)), art("ellipse", [820.0, 60.0, 80.0, 80.0], Slot(A4, 100))],
    },
    Design {
        name: "Prism",
        background: None,
        master: &[
            fade("ellipse", [760.0, -160.0, 380.0, 380.0], Slot(A1, 45), Slot(A2, 0)),
            fade("ellipse", [-140.0, 420.0, 300.0, 300.0], Slot(A3, 40), Slot(A3, 0)),
        ],
        title_background: None,
        title_light: false,
        title: &[
            fade("ellipse", [500.0, -180.0, 560.0, 560.0], Slot(A1, 70), Slot(A2, 10)),
            fade("ellipse", [-160.0, 200.0, 520.0, 520.0], Slot(A3, 60), Slot(A1, 5)),
            fade("ellipse", [640.0, 300.0, 360.0, 360.0], Slot(A2, 55), Slot(A3, 5)),
        ],
        section_background: None,
        section_light: false,
        section: &[fade("ellipse", [600.0, 100.0, 520.0, 520.0], Slot(A2, 60), Slot(A1, 5))],
    },
    Design {
        name: "Petal",
        background: Some(Hex("9DB4D3", 100)),
        master: &[
            art("card", [14.0, 14.0, 932.0, 512.0], Hex("F5F8FC", 100)),
            art("roundRect", [904.0, 60.0, 26.0, 110.0], Slot(A1, 100)),
            art("roundRect", [904.0, 180.0, 26.0, 60.0], Slot(A2, 100)),
            art("ellipse", [904.0, 250.0, 26.0, 26.0], Slot(A3, 100)),
        ],
        title_background: Some(Hex("9DB4D3", 100)),
        title_light: false,
        title: &[
            art("card", [14.0, 14.0, 932.0, 512.0], Hex("F5F8FC", 100)),
            art("flowChartDelay", [790.0, 40.0, 130.0, 80.0], Slot(A1, 100)),
            art("roundRect", [690.0, 50.0, 88.0, 34.0], Slot(A3, 100)),
            art("ellipse", [846.0, 132.0, 52.0, 52.0], Slot(A4, 100)),
            art("ellipse", [44.0, 412.0, 88.0, 88.0], Slot(A2, 100)),
            turned("flowChartDelay", [140.0, 440.0, 130.0, 60.0], 180.0, Slot(A1, 70)),
            art("roundRect", [44.0, 360.0, 120.0, 36.0], Slot(A3, 80)),
        ],
        section_background: Some(Hex("9DB4D3", 100)),
        section_light: true,
        section: &[
            art("card", [14.0, 14.0, 932.0, 512.0], Slot(A2, 100)),
            art("flowChartDelay", [760.0, 70.0, 150.0, 96.0], Slot(A1, 100)),
            art("ellipse", [820.0, 190.0, 70.0, 70.0], Slot(A3, 100)),
            art("roundRect", [60.0, 440.0, 140.0, 40.0], Hex("FFFFFF", 35)),
        ],
    },
    Design {
        name: "Nebula",
        background: None,
        master: &[
            fade("ellipse", [560.0, -320.0, 700.0, 700.0], Slot(A2, 22), Slot(A2, 0)),
            fade("ellipse", [880.0, 26.0, 56.0, 56.0], Slot(A1, 100), Slot(A2, 70)),
            fade("ellipse", [-24.0, 466.0, 96.0, 96.0], Slot(A1, 90), Slot(A2, 50)),
            art("rect", [0.0, 0.0, 960.0, 3.0], Slot(A1, 70)),
        ],
        title_background: None,
        title_light: false,
        title: &[
            fade("ellipse", [400.0, -260.0, 800.0, 800.0], Slot(A2, 30), Slot(A2, 0)),
            fade("ellipse", [60.0, 40.0, 130.0, 130.0], Slot(A1, 100), Slot(A2, 70)),
            fade("ellipse", [760.0, 340.0, 200.0, 200.0], Slot(A1, 95), Slot(A2, 60)),
            fade("ellipse", [740.0, 80.0, 46.0, 46.0], Slot(A1, 100), Slot(A2, 70)),
            fade("ellipse", [40.0, 410.0, 64.0, 64.0], Slot(A1, 90), Slot(A2, 60)),
            art("card", [130.0, 120.0, 700.0, 300.0], Hex("FFFFFF", 10)),
            frame("card", [130.0, 120.0, 700.0, 300.0], Hex("FFFFFF", 40), 1.5),
        ],
        section_background: None,
        section_light: false,
        section: &[
            fade("ellipse", [700.0, 80.0, 300.0, 300.0], Slot(A1, 95), Slot(A2, 55)),
            fade("ellipse", [620.0, 380.0, 70.0, 70.0], Slot(A1, 100), Slot(A2, 70)),
            art("rect", [60.0, 232.0, 120.0, 4.0], Slot(A1, 100)),
        ],
    },
    Design {
        name: "Violet",
        background: None,
        master: &[
            fade("rect", [0.0, 0.0, 960.0, 8.0], Slot(A1, 100), Slot(A1, 0)),
            ring([800.0, 380.0, 300.0, 300.0], Slot(A1, 55), 22.0),
            ring([856.0, 436.0, 188.0, 188.0], Slot(A2, 45), 16.0),
        ],
        title_background: None,
        title_light: false,
        title: &[
            ring([-330.0, -330.0, 560.0, 560.0], Slot(A1, 50), 56.0),
            ring([-250.0, -250.0, 400.0, 400.0], Slot(A2, 40), 40.0),
            ring([-170.0, -170.0, 240.0, 240.0], Slot(A3, 45), 28.0),
            fade("rect", [0.0, 532.0, 960.0, 8.0], Slot(A1, 0), Slot(A1, 100)),
            ring([800.0, 380.0, 300.0, 300.0], Slot(A1, 35), 22.0),
        ],
        section_background: Some(Slot(Lt2, 100)),
        section_light: false,
        section: &[
            ring([640.0, -120.0, 520.0, 520.0], Slot(A1, 55), 50.0),
            ring([720.0, -40.0, 360.0, 360.0], Slot(A2, 45), 36.0),
            art("rect", [60.0, 232.0, 120.0, 4.0], Slot(A1, 100)),
        ],
    },
];

/// The names of the designs, in gallery order.
pub fn names() -> impl Iterator<Item = &'static str> {
    DESIGNS.iter().map(|d| d.name)
}

/// Light text on a dark layout: tx1/tx2 take the light colors, bg1/bg2 the dark ones.
fn inverted() -> Vec<(String, String)> {
    [("bg1", "dk1"), ("tx1", "lt1"), ("bg2", "dk2"), ("tx2", "lt2")].iter().map(|(a, b)| ((*a).to_string(), (*b).to_string())).collect()
}

fn shape(a: &Art, sx: f64, sy: f64, id: u32, n: usize) -> Shape {
    let [x, y, w, h] = a.rect;
    let mut xf = Xfrm::new(x * sx, y * sy, w * sx, h * sy);
    xf.rot = a.rot;
    let fill = match (a.outline, a.to) {
        (Some(_), _) => Fill::None,
        (None, Some(to)) => Fill::Gradient(Gradient {
            tile: [0.0; 4],
            stops: vec![GradientStop { pos: 0.0, color: a.ink.color() }, GradientStop { pos: 1.0, color: to.color() }],
            shape: GradientShape::Linear { angle: 45.0, scaled: false },
            rotate_with_shape: true,
            flip: None,
        }),
        (None, None) => Fill::solid(a.ink.color()),
    };
    let line = a.outline.map_or_else(Line::none, |w| Line::solid(a.ink.color(), w));
    Shape {
        id: ShapeId(id),
        name: format!("{ART} {n}"),
        xfrm: Some(xf),
        // `card`: a rectangle with gently rounded corners (a round rectangle's corner at 6%).
        geom: if a.preset == "card" { Geom::Preset { name: "roundRect".into(), adj: vec![6000.0] } } else { Geom::preset(a.preset) },
        fill: Some(fill),
        line: Some(line),
        decorative: true,
        ..Default::default()
    }
}

fn is_art(s: &Shape) -> bool {
    s.ph.is_none() && s.name.starts_with(ART)
}

/// Dress `master` (and its title and section layouts) in the design named after its theme,
/// replacing any art an earlier design left. `next_id` hands out shape ids; when it runs out the
/// rest of the art is left off. A theme without a design gets plain backgrounds back.
pub fn decorate(master: &mut Master, size: Size, next_id: &mut dyn FnMut() -> Option<u32>) {
    master.shapes.retain(|s| !is_art(s));
    for l in &mut master.layouts {
        l.shapes.retain(|s| !is_art(s));
    }
    let Some(d) = DESIGNS.iter().find(|d| d.name.eq_ignore_ascii_case(&master.theme.name)) else {
        return;
    };
    let (sx, sy) = (size.width / 960.0, size.height / 540.0);
    let mut make = |list: &[Art]| -> Vec<Shape> { list.iter().enumerate().filter_map(|(n, a)| Some(shape(a, sx, sy, next_id()?, n + 1))).collect() };
    let bg = |ink: Option<Ink>, default: SchemeSlot| match ink {
        Some(i) => Background::Fill { fill: Fill::solid(i.color()) },
        None => Background::Ref { idx: 1001, color: ColorRef::scheme(default) },
    };
    let art = make(d.master);
    master.shapes.splice(0..0, art);
    master.background = Some(bg(d.background, SchemeSlot::Bg1));
    for l in &mut master.layouts {
        let (background, light, list) = match l.kind {
            LayoutType::Title => (d.title_background, d.title_light, d.title),
            LayoutType::SectionHeader => (d.section_background, d.section_light, d.section),
            _ => continue,
        };
        let art = make(list);
        l.shapes.splice(0..0, art);
        l.show_master_shapes = false;
        l.color_map = light.then(inverted);
        l.background = Some(match background {
            Some(i) => Background::Fill { fill: Fill::solid(i.color()) },
            None => bg(d.background, SchemeSlot::Bg1),
        });
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;

    #[test]
    fn every_design_has_a_theme_and_redecorating_replaces_the_art() {
        let themes = crate::theme::builtin_themes();
        for name in names() {
            let theme = themes.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no theme for design {name}")).clone();
            let p = crate::defaults::blank_presentation(crate::defaults::WIDE, theme, true);
            let m = &p.masters[0];
            let count = |m: &Master| m.shapes.iter().chain(m.layouts.iter().flat_map(|l| &l.shapes)).filter(|s| is_art(s)).count();
            let before = count(m);
            assert!(before > 0, "{name} has no art");
            let mut m2 = (**m).clone();
            let mut id = 10_000;
            decorate(&mut m2, crate::defaults::WIDE, &mut || {
                id += 1;
                Some(id)
            });
            assert_eq!(count(&m2), before, "{name}: decorating again doubled the art");
        }
    }
}
