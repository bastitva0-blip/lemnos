//! Draws the beacon tray icon (32x32 RGBA) with an optional count badge.
//! One colour plus transparency, so it works as a macOS template image.

pub const SIZE: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beacon {
    Idle,
    Running,
    Waiting,
}

/// 3x5 digits and "+", one row per byte, top bit first (bits 2..0).
const GLYPHS: [(char, [u8; 5]); 11] = [
    ('0', [0b111, 0b101, 0b101, 0b101, 0b111]),
    ('1', [0b010, 0b110, 0b010, 0b010, 0b111]),
    ('2', [0b111, 0b001, 0b111, 0b100, 0b111]),
    ('3', [0b111, 0b001, 0b111, 0b001, 0b111]),
    ('4', [0b101, 0b101, 0b111, 0b001, 0b001]),
    ('5', [0b111, 0b100, 0b111, 0b001, 0b111]),
    ('6', [0b111, 0b100, 0b111, 0b101, 0b111]),
    ('7', [0b111, 0b001, 0b001, 0b001, 0b001]),
    ('8', [0b111, 0b101, 0b111, 0b101, 0b111]),
    ('9', [0b111, 0b101, 0b111, 0b001, 0b111]),
    ('+', [0b000, 0b010, 0b111, 0b010, 0b000]),
];

fn seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return ((px - a.0).powi(2) + (py - a.1).powi(2)).sqrt(); // a point (circle badge)
    }
    let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
    ((px - a.0 - t * dx).powi(2) + (py - a.1 - t * dy).powi(2)).sqrt()
}

/// Badge label: 1..9, then "9+".
pub fn badge_label(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=9 => Some(count.to_string()),
        _ => Some("9+".to_owned()),
    }
}

/// Renders the icon in `rgb`. `badge` overlays a count in the bottom-right corner
/// (Windows; macOS shows the count as text next to the icon instead).
pub fn render(state: Beacon, badge: Option<&str>, rgb: [u8; 3]) -> Vec<u8> {
    // Badge geometry (pixels): a circle for one character, a pill for two.
    let wide = badge.is_some_and(|b| b.chars().count() > 1);
    let (bx0, bx1, by, br) = if wide {
        (21.0, 24.0, 24.0, 8.0)
    } else {
        (24.0, 24.0, 24.0, 8.0)
    };
    let badge_dist = |x: f32, y: f32| seg_dist(x, y, (bx0, by), (bx1, by)) - br;
    let label_px = |x: f32, y: f32| -> bool {
        let Some(label) = badge else { return false };
        let chars: Vec<char> = label.chars().collect();
        let scale = 2.0;
        let width = (chars.len() as f32 * 4.0 - 1.0) * scale;
        let (left, top) = ((bx0 + bx1) / 2.0 - width / 2.0, by - 5.0);
        let (cx, cy) = (((x - left) / scale).floor(), ((y - top) / scale).floor());
        if cy < 0.0 || cy >= 5.0 || cx < 0.0 {
            return false;
        }
        let (i, col) = ((cx as usize) / 4, (cx as usize) % 4);
        let Some(rows) = chars.get(i).and_then(|c| GLYPHS.iter().find(|g| g.0 == *c)) else {
            return false;
        };
        col < 3 && rows.1[cy as usize] >> (2 - col) & 1 == 1
    };

    // The beacon, in 16-unit design space scaled to 32px; moved left to make room for a badge.
    let shift = if badge.is_some() { 4.0 } else { 0.0 };
    let beacon = |x: f32, y: f32| -> bool {
        let (u, v) = ((x + shift) / 2.0, y / 2.0);
        if seg_dist(u, v, (8.0, 10.0), (8.0, 15.0)) <= 1.0 {
            return true;
        }
        let d = ((u - 8.0).powi(2) + (v - 6.0).powi(2)).sqrt();
        let dot = match state {
            Beacon::Idle => (d - 2.6).abs() <= 0.8,
            _ => d <= 3.4,
        };
        let rays = state == Beacon::Waiting
            && (seg_dist(u, v, (2.4, 1.2), (4.3, 3.1)) <= 0.8
                || seg_dist(u, v, (13.6, 1.2), (11.7, 3.1)) <= 0.8);
        dot || rays
    };

    let mut out = vec![0u8; SIZE * SIZE * 4];
    const SS: usize = 4; // supersampling per axis
    for py in 0..SIZE {
        for px in 0..SIZE {
            let mut hits = 0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32;
                    let on = if badge.is_some() {
                        let bd = badge_dist(x, y);
                        if bd <= 0.0 {
                            !label_px(x, y) // digits are cut out of the filled badge
                        } else {
                            bd > 1.5 && beacon(x, y) // keep a gap between badge and beacon
                        }
                    } else {
                        beacon(x, y)
                    };
                    hits += on as u32;
                }
            }
            let i = (py * SIZE + px) * 4;
            out[i..i + 3].copy_from_slice(&rgb);
            out[i + 3] = (hits * 255 / (SS * SS) as u32) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(img: &[u8], x: usize, y: usize) -> u8 {
        img[(y * SIZE + x) * 4 + 3]
    }

    #[test]
    fn idle_dot_is_hollow_and_running_is_solid() {
        let idle = render(Beacon::Idle, None, [0, 0, 0]);
        let running = render(Beacon::Running, None, [0, 0, 0]);
        assert_eq!(alpha(&idle, 16, 12), 0, "centre of the idle dot is empty");
        assert_eq!(alpha(&running, 16, 12), 255);
        assert_eq!(alpha(&idle, 16, 26), 255, "post");
    }

    #[test]
    fn waiting_adds_rays_and_badge_cuts_digits() {
        let waiting = render(Beacon::Waiting, None, [255, 255, 255]);
        assert!(alpha(&waiting, 6, 4) > 128, "left ray");
        assert_eq!(alpha(&render(Beacon::Running, None, [0, 0, 0]), 6, 4), 0);
        let badged = render(Beacon::Waiting, Some("1"), [0, 0, 0]);
        assert_eq!(alpha(&badged, 18, 24), 255, "badge fill left of the digit");
        assert_eq!(alpha(&badged, 24, 20), 0, "digit stroke is cut out");
        assert_eq!(badge_label(12).as_deref(), Some("9+"));
        assert_eq!(badge_label(0), None);
    }
}
