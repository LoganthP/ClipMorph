//! Colour parsing, conversion, naming and perceptual comparison.

use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorInfo {
    pub hex: String,
    pub rgb: String,
    pub hsl: String,
    pub name: &'static str,
}

impl Rgb {
    pub fn from_u32(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub fn to_u32(self) -> u32 {
        (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32
    }
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
    pub fn hsl(self) -> (u16, u8, u8) {
        let [r, g, b] = [self.0, self.1, self.2].map(|c| c as f64 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let l = (max + min) / 2.0;
        let d = max - min;
        if d == 0.0 {
            return (0, 0, (l * 100.0).round() as u8);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (
            ((h * 60.0).round() as u16) % 360,
            (s * 100.0).round() as u8,
            (l * 100.0).round() as u8,
        )
    }
    pub fn from_hsl(h: f64, s: f64, l: f64) -> Self {
        let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let h = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as u8 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        let f = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Self(f(r), f(g), f(b))
    }
    pub fn lab(self) -> [f64; 3] {
        let lin = |c: u8| {
            let c = c as f64 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (lin(self.0), lin(self.1), lin(self.2));
        let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
        let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
        let f = |t: f64| {
            if t > 216.0 / 24389.0 {
                t.cbrt()
            } else {
                (24389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let (x, y, z) = (f(x), f(y), f(z));
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }
    pub fn info(self) -> ColorInfo {
        let (h, s, l) = self.hsl();
        ColorInfo {
            hex: self.hex(),
            rgb: format!("rgb({}, {}, {})", self.0, self.1, self.2),
            hsl: format!("hsl({h}, {s}%, {l}%)"),
            name: self.name(),
        }
    }
    /// The nearest CSS colour name.
    pub fn name(self) -> &'static str {
        let lab = self.lab();
        NAMED_LAB
            .iter()
            .min_by(|a, b| delta_e(lab, a.1).total_cmp(&delta_e(lab, b.1)))
            .map(|n| n.0)
            .unwrap_or("black")
    }
}

/// CIEDE2000. Below about 1 is imperceptible, below about 10 looks like the same family.
pub fn delta_e(a: [f64; 3], b: [f64; 3]) -> f64 {
    let ([l1, a1, b1], [l2, a2, b2]) = (a, b);
    let c_mean = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
    let pow7 = |v: f64| v.powi(7);
    let g = 0.5 * (1.0 - (pow7(c_mean) / (pow7(c_mean) + pow7(25.0))).sqrt());
    let (a1p, a2p) = (a1 * (1.0 + g), a2 * (1.0 + g));
    let (c1, c2) = (a1p.hypot(b1), a2p.hypot(b2));
    let hue = |a: f64, b: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        }
    };
    let (h1, h2) = (hue(a1p, b1), hue(a2p, b2));
    let dl = l2 - l1;
    let dc = c2 - c1;
    let dh = if c1 * c2 == 0.0 {
        0.0
    } else {
        let d = h2 - h1;
        if d > 180.0 {
            d - 360.0
        } else if d < -180.0 {
            d + 360.0
        } else {
            d
        }
    };
    let dhp = 2.0 * (c1 * c2).sqrt() * (dh / 2.0).to_radians().sin();
    let lm = (l1 + l2) / 2.0;
    let cm = (c1 + c2) / 2.0;
    let hm = if c1 * c2 == 0.0 {
        h1 + h2
    } else if (h1 - h2).abs() <= 180.0 {
        (h1 + h2) / 2.0
    } else if h1 + h2 < 360.0 {
        (h1 + h2 + 360.0) / 2.0
    } else {
        (h1 + h2 - 360.0) / 2.0
    };
    let cos = |d: f64| d.to_radians().cos();
    let t = 1.0 - 0.17 * cos(hm - 30.0) + 0.24 * cos(2.0 * hm) + 0.32 * cos(3.0 * hm + 6.0)
        - 0.20 * cos(4.0 * hm - 63.0);
    let sl = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cm;
    let sh = 1.0 + 0.015 * cm * t;
    let theta = 30.0 * (-((hm - 275.0) / 25.0).powi(2)).exp();
    let rc = 2.0 * (pow7(cm) / (pow7(cm) + pow7(25.0))).sqrt();
    let rt = -rc * (2.0 * theta).to_radians().sin();
    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhp / sh).powi(2) + rt * (dc / sc) * (dhp / sh))
        .max(0.0)
        .sqrt()
}

static HEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^|[^0-9a-z&/#_-])#([0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b").unwrap()
});
static RGB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\brgba?\(\s*(\d{1,3})\s*[, ]\s*(\d{1,3})\s*[, ]\s*(\d{1,3})\s*(?:[,/]\s*[\d.]+%?\s*)?\)").unwrap()
});
static HSL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bhsla?\(\s*(-?\d{1,3}(?:\.\d+)?)(?:deg)?\s*[, ]\s*(\d{1,3}(?:\.\d+)?)%\s*[, ]\s*(\d{1,3}(?:\.\d+)?)%\s*(?:[,/]\s*[\d.]+%?\s*)?\)").unwrap()
});

fn hex_digits(s: &str) -> Option<Rgb> {
    let s = match s.len() {
        3 | 4 => s.chars().take(3).flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => s[..6].to_string(),
        _ => return None,
    };
    u32::from_str_radix(&s, 16).ok().map(Rgb::from_u32)
}

/// Finds colours in text or code, in order, without duplicates.
pub fn find(text: &str, max: usize) -> Vec<Rgb> {
    let mut hits: Vec<(usize, Rgb)> = Vec::new();
    for m in HEX.captures_iter(text).take(max * 4) {
        let digits = &m[2];
        // "#123" is far more often an issue number than a colour.
        if digits.len() <= 4 && digits.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Some(c) = hex_digits(digits) {
            hits.push((m.get(2).unwrap().start(), c));
        }
    }
    for m in RGB.captures_iter(text).take(max * 4) {
        let v: Vec<u16> = (1..=3).filter_map(|i| m[i].parse().ok()).collect();
        if v.len() == 3 && v.iter().all(|c| *c <= 255) {
            hits.push((
                m.get(0).unwrap().start(),
                Rgb(v[0] as u8, v[1] as u8, v[2] as u8),
            ));
        }
    }
    for m in HSL.captures_iter(text).take(max * 4) {
        let v: Vec<f64> = (1..=3).filter_map(|i| m[i].parse().ok()).collect();
        if v.len() == 3 && v[1] <= 100.0 && v[2] <= 100.0 {
            hits.push((
                m.get(0).unwrap().start(),
                Rgb::from_hsl(v[0], v[1] / 100.0, v[2] / 100.0),
            ));
        }
    }
    hits.sort_by_key(|h| h.0);
    let mut out = Vec::new();
    for (_, c) in hits {
        if !out.contains(&c) {
            out.push(c);
            if out.len() == max {
                break;
            }
        }
    }
    out
}

/// Parses a whole string as one colour: `#69B8AE`, `69b8ae`, `rgb(...)`, `hsl(...)`, `105, 184, 174` or a name.
pub fn parse(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_end_matches(';').trim();
    if s.is_empty() || s.len() > 64 {
        return None;
    }
    let bare = s.strip_prefix('#').unwrap_or(s);
    if bare.bytes().all(|b| b.is_ascii_hexdigit())
        && (s.starts_with('#') || bare.len() == 6)
        && matches!(bare.len(), 3 | 4 | 6 | 8)
    {
        return hex_digits(bare);
    }
    for re in [&RGB, &HSL] {
        if re
            .find(s)
            .is_some_and(|m| m.start() == 0 && m.end() == s.len())
        {
            return find(s, 1).first().copied();
        }
    }
    let parts: Vec<&str> = s.split(',').map(str::trim).collect();
    if let [r, g, b] = parts[..] {
        if let (Ok(r), Ok(g), Ok(b)) = (r.parse(), g.parse(), b.parse()) {
            return Some(Rgb(r, g, b));
        }
    }
    let key: String = s.to_lowercase().chars().filter(|c| *c != ' ').collect();
    NAMED
        .iter()
        .find(|n| n.0 == key)
        .map(|n| Rgb::from_u32(n.1))
}

/// A clip counts as a colour only when the whole text is an unambiguous colour value.
pub fn parse_clip(s: &str) -> Option<Rgb> {
    let s = s.trim();
    let explicit = s.starts_with('#')
        || s.get(..3)
            .is_some_and(|p| p.eq_ignore_ascii_case("rgb") || p.eq_ignore_ascii_case("hsl"));
    if !explicit {
        return None;
    }
    let digits_only = s[1..].bytes().all(|b| b.is_ascii_digit());
    if s.starts_with('#') && s.len() <= 5 && digits_only {
        return None;
    }
    parse(s)
}

static NAMED_LAB: LazyLock<Vec<(&'static str, [f64; 3])>> = LazyLock::new(|| {
    NAMED
        .iter()
        .map(|(n, v)| (*n, Rgb::from_u32(*v).lab()))
        .collect()
});

#[rustfmt::skip]
pub const NAMED: &[(&str, u32)] = &[
    ("aliceblue", 0xF0F8FF), ("antiquewhite", 0xFAEBD7), ("aqua", 0x00FFFF), ("aquamarine", 0x7FFFD4), ("azure",
    0xF0FFFF), ("beige", 0xF5F5DC), ("bisque", 0xFFE4C4), ("black", 0x000000), ("blanchedalmond", 0xFFEBCD),
    ("blue", 0x0000FF), ("blueviolet", 0x8A2BE2), ("brown", 0xA52A2A), ("burlywood", 0xDEB887), ("cadetblue",
    0x5F9EA0), ("chartreuse", 0x7FFF00), ("chocolate", 0xD2691E), ("coral", 0xFF7F50), ("cornflowerblue",
    0x6495ED), ("cornsilk", 0xFFF8DC), ("crimson", 0xDC143C), ("cyan", 0x00FFFF), ("darkblue", 0x00008B),
    ("darkcyan", 0x008B8B), ("darkgoldenrod", 0xB8860B), ("darkgray", 0xA9A9A9), ("darkgreen", 0x006400),
    ("darkgrey", 0xA9A9A9), ("darkkhaki", 0xBDB76B), ("darkmagenta", 0x8B008B), ("darkolivegreen", 0x556B2F),
    ("darkorange", 0xFF8C00), ("darkorchid", 0x9932CC), ("darkred", 0x8B0000), ("darksalmon", 0xE9967A),
    ("darkseagreen", 0x8FBC8F), ("darkslateblue", 0x483D8B), ("darkslategray", 0x2F4F4F), ("darkslategrey",
    0x2F4F4F), ("darkturquoise", 0x00CED1), ("darkviolet", 0x9400D3), ("deeppink", 0xFF1493), ("deepskyblue",
    0x00BFFF), ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1E90FF), ("firebrick", 0xB22222),
    ("floralwhite", 0xFFFAF0), ("forestgreen", 0x228B22), ("fuchsia", 0xFF00FF), ("gainsboro", 0xDCDCDC),
    ("ghostwhite", 0xF8F8FF), ("gold", 0xFFD700), ("goldenrod", 0xDAA520), ("gray", 0x808080), ("green",
    0x008000), ("greenyellow", 0xADFF2F), ("grey", 0x808080), ("honeydew", 0xF0FFF0), ("hotpink", 0xFF69B4),
    ("indianred", 0xCD5C5C), ("indigo", 0x4B0082), ("ivory", 0xFFFFF0), ("khaki", 0xF0E68C), ("lavender",
    0xE6E6FA), ("lavenderblush", 0xFFF0F5), ("lawngreen", 0x7CFC00), ("lemonchiffon", 0xFFFACD), ("lightblue",
    0xADD8E6), ("lightcoral", 0xF08080), ("lightcyan", 0xE0FFFF), ("lightgoldenrodyellow", 0xFAFAD2),
    ("lightgray", 0xD3D3D3), ("lightgreen", 0x90EE90), ("lightgrey", 0xD3D3D3), ("lightpink", 0xFFB6C1),
    ("lightsalmon", 0xFFA07A), ("lightseagreen", 0x20B2AA), ("lightskyblue", 0x87CEFA), ("lightslategray",
    0x778899), ("lightslategrey", 0x778899), ("lightsteelblue", 0xB0C4DE), ("lightyellow", 0xFFFFE0), ("lime",
    0x00FF00), ("limegreen", 0x32CD32), ("linen", 0xFAF0E6), ("magenta", 0xFF00FF), ("maroon", 0x800000),
    ("mediumaquamarine", 0x66CDAA), ("mediumblue", 0x0000CD), ("mediumorchid", 0xBA55D3), ("mediumpurple",
    0x9370DB), ("mediumseagreen", 0x3CB371), ("mediumslateblue", 0x7B68EE), ("mediumspringgreen", 0x00FA9A),
    ("mediumturquoise", 0x48D1CC), ("mediumvioletred", 0xC71585), ("midnightblue", 0x191970), ("mintcream",
    0xF5FFFA), ("mistyrose", 0xFFE4E1), ("moccasin", 0xFFE4B5), ("navajowhite", 0xFFDEAD), ("navy", 0x000080),
    ("oldlace", 0xFDF5E6), ("olive", 0x808000), ("olivedrab", 0x6B8E23), ("orange", 0xFFA500), ("orangered",
    0xFF4500), ("orchid", 0xDA70D6), ("palegoldenrod", 0xEEE8AA), ("palegreen", 0x98FB98), ("paleturquoise",
    0xAFEEEE), ("palevioletred", 0xDB7093), ("papayawhip", 0xFFEFD5), ("peachpuff", 0xFFDAB9), ("peru",
    0xCD853F), ("pink", 0xFFC0CB), ("plum", 0xDDA0DD), ("powderblue", 0xB0E0E6), ("purple", 0x800080),
    ("rebeccapurple", 0x663399), ("red", 0xFF0000), ("rosybrown", 0xBC8F8F), ("royalblue", 0x4169E1),
    ("saddlebrown", 0x8B4513), ("salmon", 0xFA8072), ("sandybrown", 0xF4A460), ("seagreen", 0x2E8B57),
    ("seashell", 0xFFF5EE), ("sienna", 0xA0522D), ("silver", 0xC0C0C0), ("skyblue", 0x87CEEB), ("slateblue",
    0x6A5ACD), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xFFFAFA), ("springgreen", 0x00FF7F),
    ("steelblue", 0x4682B4), ("tan", 0xD2B48C), ("teal", 0x008080), ("thistle", 0xD8BFD8), ("tomato", 0xFF6347),
    ("turquoise", 0x40E0D0), ("violet", 0xEE82EE), ("wheat", 0xF5DEB3), ("white", 0xFFFFFF), ("whitesmoke",
    0xF5F5F5), ("yellow", 0xFFFF00), ("yellowgreen", 0x9ACD32),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_notations() {
        let teal = Rgb(0x69, 0xB8, 0xAE);
        for s in [
            "#69B8AE",
            "69b8ae",
            "#69B8AEFF",
            "rgb(105, 184, 174)",
            "rgb(105 184 174 / 50%)",
            "105, 184, 174",
            "#69B8AE;",
        ] {
            assert_eq!(parse(s), Some(teal), "{s}");
        }
        assert_eq!(parse("#fff"), Some(Rgb(255, 255, 255)));
        assert_eq!(parse("hsl(0, 100%, 50%)"), Some(Rgb(255, 0, 0)));
        assert_eq!(parse("Rebecca Purple"), Some(Rgb(102, 51, 153)));
        for s in ["", "#12", "rgb(300,0,0)", "hello", "#ggg", "é#"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }

    #[test]
    fn hsl_round_trips_and_formats() {
        let i = Rgb(105, 184, 174).info();
        assert_eq!(i.hsl, "hsl(172, 36%, 57%)");
        assert_eq!(i.rgb, "rgb(105, 184, 174)");
        assert_eq!(Rgb::from_hsl(240.0, 1.0, 0.5), Rgb(0, 0, 255));
        assert_eq!(Rgb(255, 0, 0).name(), "red");
    }

    #[test]
    fn delta_e_matches_published_reference_pairs() {
        // Sharma, Wu & Dalal (2005) test data.
        for (a, b, want) in [
            ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
            ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
            ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
            (
                [60.2574, -34.0099, 36.2677],
                [60.4626, -34.1751, 39.4387],
                1.2644,
            ),
            (
                [2.0776, 0.0795, -1.1350],
                [0.9033, -0.0636, -0.5514],
                0.9082,
            ),
        ] {
            assert!((delta_e(a, b) - want).abs() < 1e-4, "{}", delta_e(a, b));
        }
    }

    #[test]
    fn finds_colours_in_code_but_not_issue_numbers_or_anchors() {
        let css = "a{color:#24372F;background:rgb(105,184,174)} /* fixes #123 */ b{border:1px solid #24372f}";
        assert_eq!(
            find(css, 10),
            vec![Rgb(0x24, 0x37, 0x2F), Rgb(105, 184, 174)]
        );
        assert!(find("https://x.dev/page#facade and &#8217;", 10).is_empty());
        assert_eq!(parse_clip("#123"), None);
        assert_eq!(parse_clip("tomato"), None);
        assert_eq!(parse_clip(" #E98F72 "), Some(Rgb(0xE9, 0x8F, 0x72)));
    }
}
