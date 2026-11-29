//! Colours and type. All colours come from one `Palette` (no raw colours outside this file). The tokens are
//! AutoNode / AkulavBox's, light and dark (following the system unless Settings says otherwise), with FFR's
//! category colours.

use gpui::{rgb, rgba, Rgba};

use ffr_core::kinds::Category;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Rgba,
    pub surface: Rgba,
    pub surface2: Rgba,
    pub raised: Rgba,
    pub border: Rgba,
    pub border2: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub faint: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub on_accent: Rgba,
    pub brand_a: Rgba,
    pub brand_b: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub images: Rgba,
    pub video: Rgba,
    pub audio: Rgba,
    pub documents: Rgba,
    pub archives: Rgba,
    pub other: Rgba,
    pub map_unread: Rgba,
    pub scrim: Rgba,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x0a0c11),
            surface: rgb(0x13161d),
            surface2: rgb(0x1b1f28),
            raised: rgb(0x262b36),
            border: rgba(0xffffff17),
            border2: rgba(0xffffff26),
            text: rgb(0xf2f4f8),
            muted: rgb(0xc3c8d3),
            faint: rgb(0x868d9c),
            accent: rgb(0x5b9dff),
            accent_soft: rgba(0x5b9dff29),
            on_accent: rgb(0xffffff),
            brand_a: rgb(0x3a8dff),
            brand_b: rgb(0x5e5ce6),
            success: rgb(0x30d158),
            warning: rgb(0xffb340),
            danger: rgb(0xff6961),
            images: rgb(0x60cdff),
            video: rgb(0xb47cff),
            audio: rgb(0x2bc4a9),
            documents: rgb(0xf2a93b),
            archives: rgb(0xe86e5a),
            other: rgb(0x8a91a0),
            map_unread: rgb(0x262b36),
            scrim: rgba(0x00000099),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xf4f6fa),
            surface: rgb(0xffffff),
            surface2: rgb(0xf0f2f7),
            raised: rgb(0xe5e8ef),
            border: rgba(0x141e3c17),
            border2: rgba(0x141e3c26),
            text: rgb(0x141821),
            muted: rgb(0x4b5261),
            faint: rgb(0x7d8494),
            accent: rgb(0x2d6fe8),
            accent_soft: rgba(0x2d6fe81f),
            on_accent: rgb(0xffffff),
            brand_a: rgb(0x3a8dff),
            brand_b: rgb(0x5e5ce6),
            success: rgb(0x1f9d3e),
            warning: rgb(0xb25e00),
            danger: rgb(0xd70015),
            images: rgb(0x005fb8),
            video: rgb(0x7e3fd1),
            audio: rgb(0x0c7d6b),
            documents: rgb(0x9a5b00),
            archives: rgb(0xb93a26),
            other: rgb(0x5c6370),
            map_unread: rgb(0xe5e8ef),
            scrim: rgba(0x0a102052),
        }
    }

    pub fn category(&self, c: Category) -> Rgba {
        match c {
            Category::Images => self.images,
            Category::Video => self.video,
            Category::Audio => self.audio,
            Category::Documents => self.documents,
            Category::Archives => self.archives,
            Category::Other => self.other,
        }
    }

    /// A colour with another opacity (soft fills behind icons and chips).
    pub fn soft(c: Rgba, alpha: f32) -> Rgba {
        Rgba { a: alpha, ..c }
    }

    /// WCAG contrast ratio between two colours.
    #[cfg(test)]
    pub fn contrast(a: Rgba, b: Rgba) -> f32 {
        fn lum(c: Rgba) -> f32 {
            let f = |v: f32| {
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
}

/// Segoe UI Variable on Windows (the system's); Inter (bundled) elsewhere. JetBrains Mono for offsets and hex.
pub const FONT: &str = if cfg!(windows) {
    "Segoe UI Variable Text"
} else {
    "Inter"
};
pub const MONO: &str = "JetBrains Mono";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_in_both_themes() {
        for p in [Palette::dark(), Palette::light()] {
            assert!(Palette::contrast(p.text, p.bg) >= 4.5);
            assert!(Palette::contrast(p.muted, p.surface) >= 4.5);
            for c in [p.success, p.warning, p.danger, p.accent] {
                assert!(
                    Palette::contrast(c, p.surface) >= 3.0,
                    "{c:?} on {:?}",
                    p.surface
                );
            }
        }
    }
}
