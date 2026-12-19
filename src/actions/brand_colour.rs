//! The site's brand colour, and the shades the stylesheet is drawn from.
//!
//! app.css points `--primary` and `--ring` at the `--color-brand-*` scale, so the whole interface
//! is recoloured by printing new variables after the compiled stylesheet: no rebuild, one build
//! for every install. An administrator picks one hex; the other ten shades are derived in OKLCH,
//! which keeps the ramp even to the eye where stepping RGB would not.

use std::f64::consts::PI;

use crate::models::{Brand, BrandPalette};

pub const SHADES: [u16; 11] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];

/// The shade the chosen hex lands on. Buttons are brand-600 in the light theme, so they come
/// out exactly the colour somebody picked.
pub const ANCHOR: u16 = 600;

/// The shade dark-theme buttons use: one lighter, so they still read on a dark background.
pub const DARK_ANCHOR: u16 = 500;

/// An even OKLCH lightness curve, close to Tailwind's own. `scale` bends it so the anchor sits
/// on the chosen colour.
const LIGHTNESS: [f64; 11] = [0.975, 0.945, 0.89, 0.82, 0.745, 0.665, 0.575, 0.49, 0.415, 0.345, 0.26];

const WHITE: &str = "#ffffff";

/// Eleven shades keyed by `SHADES`, the colour itself on `ANCHOR`.
#[derive(Clone, Debug, PartialEq)]
pub struct Scale(Vec<(u16, String)>);

impl Scale {
    pub fn shade(&self, shade: u16) -> &str {
        self.0
            .iter()
            .find(|(key, _)| *key == shade)
            .map(|(_, hex)| hex.as_str())
            .expect("every scale holds every shade")
    }

    pub fn iter(&self) -> impl Iterator<Item = (u16, &str)> {
        self.0.iter().map(|(shade, hex)| (*shade, hex.as_str()))
    }
}

/// The `<style>` body the root view prints after the compiled stylesheet. Empty for the teal
/// app.css was compiled with: that ramp is Tailwind's own, tuned by hand, and a generated one
/// over it would shift every shade but the anchor for nothing.
///
/// Unlayered, so it outranks the theme layer; the dark text colour is restated because app.css
/// sets it on `.dark`, which a `:root` rule printed later would otherwise override.
pub fn styles(brand: &Brand) -> String {
    let primary = brand.primary();
    if primary == BrandPalette::Teal.primary().unwrap_or_default() {
        return String::new();
    }

    let scale = scale(&primary);
    let mut light: Vec<String> = scale
        .iter()
        .map(|(shade, hex)| format!("--color-brand-{shade}:{hex}"))
        .collect();
    light.push(format!("--primary-foreground:{}", foreground(&primary)));

    let dark_foreground = match foreground(scale.shade(DARK_ANCHOR)) == WHITE {
        true => WHITE,
        false => "var(--color-brand-950)",
    };

    format!(
        ":root{{{}}}.dark{{--primary-foreground:{dark_foreground}}}",
        light.join(";")
    )
}

/// The text colour for a button filled with this hex: white where it reads at 3:1 or better
/// (the large-text bar a bold label meets), else the deep end of the same colour.
pub fn foreground(hex: &str) -> String {
    match contrast(hex, WHITE) >= 3.0 {
        true => WHITE.to_owned(),
        false => scale(hex).shade(900).to_owned(),
    }
}

pub fn scale(hex: &str) -> Scale {
    let hex = normalize(hex).unwrap_or_else(|| BrandPalette::Teal.primary().unwrap_or_default().to_owned());
    let (base_l, base_c, hue) = to_oklch(&hex);
    let curve = lightness(ANCHOR);
    let white = lightness(50);

    let shades = SHADES
        .iter()
        .map(|&shade| {
            if shade == ANCHOR {
                return (shade, hex.clone());
            }

            // Lighter shades cover the share of the way to white the even curve does from the
            // anchor; darker ones keep the curve's ratio to it.
            let l = match shade < ANCHOR {
                true => base_l + (white - base_l) * (lightness(shade) - curve) / (white - curve).max(0.01),
                false => base_l * lightness(shade) / curve,
            };

            // Chroma eases off at both ends, so a 50 is a tint rather than a pastel and a 950 a
            // deep shade rather than mud. A dark anchor holds little chroma only because it is
            // dark, so its lighter shades may take as much more as their lightness has room for,
            // or the ramp above a deep colour fades to grey.
            let c = match shade < ANCHOR {
                true => {
                    base_c
                        * ((1.0 - l) / 0.25).powf(0.8).min(1.0)
                        * (chroma_room(l) / chroma_room(base_l).max(0.05)).max(1.0)
                }
                false => base_c * (l / base_l.max(0.01)).powf(0.9),
            };

            (shade, from_oklch(l, c.min(0.37), hue))
        })
        .collect();

    Scale(shades)
}

/// "#abc", "abc", "#AABBCC" and "aabbcc" all become "#aabbcc"; anything else is None.
pub fn normalize(hex: &str) -> Option<String> {
    let hex = hex.trim().trim_start_matches('#').to_ascii_lowercase();
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    match hex.len() {
        3 => Some(format!("#{}", hex.chars().flat_map(|c| [c, c]).collect::<String>())),
        6 => Some(format!("#{hex}")),
        _ => None,
    }
}

/// WCAG contrast ratio between two hexes, 1 to 21.
pub fn contrast(first: &str, second: &str) -> f64 {
    let (a, b) = (luminance(first), luminance(second));

    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn lightness(shade: u16) -> f64 {
    let index = SHADES.iter().position(|&key| key == shade).unwrap_or(0);

    LIGHTNESS[index]
}

/// A rough measure of how much chroma sRGB holds at a lightness: none at black or white, most in
/// the middle. Only ever used as a ratio.
fn chroma_room(lightness: f64) -> f64 {
    (PI * lightness.clamp(0.0, 1.0)).sin()
}

fn luminance(hex: &str) -> f64 {
    let [r, g, b] = to_rgb(hex).map(to_linear);

    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn to_rgb(hex: &str) -> [f64; 3] {
    let hex = normalize(hex).unwrap_or_else(|| "#000000".to_owned());
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap_or(0) as f64 / 255.0;

    [channel(1), channel(3), channel(5)]
}

fn to_linear(channel: f64) -> f64 {
    match channel <= 0.04045 {
        true => channel / 12.92,
        false => ((channel + 0.055) / 1.055).powf(2.4),
    }
}

fn from_linear(channel: f64) -> f64 {
    match channel <= 0.0031308 {
        true => channel * 12.92,
        false => 1.055 * channel.powf(1.0 / 2.4) - 0.055,
    }
}

/// Lightness, chroma, and hue in radians.
fn to_oklch(hex: &str) -> (f64, f64, f64) {
    let [r, g, b] = to_rgb(hex).map(to_linear);

    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();

    let lightness = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;

    (lightness, a.hypot(bb), bb.atan2(a))
}

/// Back to a hex, giving up chroma until the colour fits inside sRGB. A clamped channel would
/// shift the hue instead; less saturation keeps it.
fn from_oklch(lightness: f64, chroma: f64, hue: f64) -> String {
    let lightness = lightness.clamp(0.0, 1.0);
    let mut rgb = oklch_to_linear(lightness, chroma, hue);

    if !in_gamut(rgb) {
        let (mut low, mut high) = (0.0, chroma);
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            match in_gamut(oklch_to_linear(lightness, middle, hue)) {
                true => low = middle,
                false => high = middle,
            }
        }
        rgb = oklch_to_linear(lightness, low, hue);
    }

    rgb.iter()
        .map(|&channel| {
            let value = (from_linear(channel.max(0.0)).clamp(0.0, 1.0) * 255.0).round() as u8;
            format!("{value:02x}")
        })
        .fold(String::from("#"), |hex, pair| hex + &pair)
}

fn oklch_to_linear(lightness: f64, chroma: f64, hue: f64) -> [f64; 3] {
    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());

    let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (lightness - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (lightness - 0.0894841775 * a - 1.2914855480 * b).powi(3);

    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|channel| (-0.0001..=1.0001).contains(channel))
}
