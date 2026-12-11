//! The top bar's backdrop, drawn by code (the asset policy allows no
//! picture files): a night coast facing a city across the water. A violet
//! sky glowing over the skyline, towers with lit windows and neon edges,
//! their light broken up in the water, a line of surf on the sand, and palm
//! silhouettes rimmed in the city's purple.
//!
//! The scene is painted once, wider and taller than the bar ([`WIDTH`] by
//! [`HEIGHT`] points). The bar shows its middle and its bottom: the beach
//! always lies under the tabs, and a wider window shows more of the coast.
//! Distances are in points, `y` measured up from the bottom edge.

#![allow(clippy::needless_range_loop)] // pixel loops read best indexed
#![allow(clippy::too_many_arguments)] // the painters take a box and a colour

use crate::art::{Canvas, Pt, fill, shift};

/// The scene's size in points.
pub const WIDTH: f32 = 2600.0;
pub const HEIGHT: f32 = 150.0;

/// Where the water meets the sky, and where the sand meets the water.
const HORIZON: f32 = 46.0;
const SHORE: f32 = 21.0;

/// A small fixed random sequence (xorshift): the same scene at every start.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9e37_79b9_7f4a_7c15 | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
    fn chance(&mut self, p: f32) -> bool {
        self.range(0.0, 1.0) < p
    }
}

/// Smooth value noise in about [0, 1].
fn noise(x: f32, y: f32) -> f32 {
    fn hash(x: i32, y: i32) -> f32 {
        let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
        h ^= h >> 15;
        h = h.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 13;
        (h & 0xffff) as f32 / 65535.0
    }
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (fx as i32, fy as i32);
    let a = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
    let b = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
    a + (b - a) * sy
}

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn add(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A building of the skyline: its left and right edges and its roof, in
/// points; how far off it stands (0 near, 1 far, in the haze); and a spire's
/// height above the roof (0: none).
struct Tower {
    left: f32,
    right: f32,
    roof: f32,
    far: f32,
    spire: f32,
    /// A neon edge: its colour, or none.
    neon: Option<u32>,
    seed: u64,
}

/// The skyline: a hazy far row along the whole width, and the city itself,
/// tallest a little right of the middle.
fn skyline() -> Vec<Tower> {
    let mut rng = Rng::new(7);
    let mut towers = Vec::new();
    // The far row, low and hazy.
    let mut x = 0.0;
    while x < WIDTH {
        let w = rng.range(10.0, 34.0);
        let city = (-((x - WIDTH * 0.56) / (WIDTH * 0.24)).powi(2)).exp();
        let roof = HORIZON + rng.range(4.0, 12.0) + 26.0 * city * rng.range(0.4, 1.0);
        towers.push(Tower { left: x, right: x + w, roof, far: 1.0, spire: 0.0, neon: None, seed: rng.next() });
        x += w + rng.range(-3.0, 2.0);
    }
    // The city, nearer.
    let mut x = WIDTH * 0.30;
    while x < WIDTH * 0.86 {
        let w = rng.range(9.0, 30.0);
        let centre = (x - WIDTH * 0.57) / (WIDTH * 0.13);
        let city = (-centre * centre).exp();
        let mut roof = HORIZON + rng.range(6.0, 16.0) + 52.0 * city * rng.range(0.5, 1.05);
        let mut spire = 0.0;
        if rng.chance(0.08 + 0.25 * city) {
            roof += rng.range(8.0, 18.0) * city;
            spire = if rng.chance(0.5) { rng.range(5.0, 12.0) } else { 0.0 };
        }
        let neon = if rng.chance(0.16 + 0.2 * city) {
            Some([0xc04dff, 0xff4fb8, 0x46d9ff, 0x9a6bff][(rng.next() % 4) as usize])
        } else {
            None
        };
        towers.push(Tower { left: x, right: x + w, roof: roof.min(HEIGHT - 6.0), far: rng.range(0.0, 0.35), spire, neon, seed: rng.next() });
        x += w + rng.range(-4.0, 3.0);
    }
    towers
}

/// The palms: each a trunk from the sand to its crown, and its fronds.
fn palms() -> Vec<Vec<Pt>> {
    let mut polys = Vec::new();
    // Trunk base (x), how far the crown leans, its height, the fronds'
    // length, and a seed.
    let trees: [(f32, f32, f32, f32, u64); 4] = [
        (WIDTH * 0.5 - 455.0, 26.0, 118.0, 36.0, 11),
        (WIDTH * 0.5 - 395.0, -18.0, 96.0, 30.0, 12),
        (WIDTH * 0.5 + 470.0, -30.0, 124.0, 38.0, 13),
        (WIDTH * 0.5 + 548.0, 16.0, 88.0, 28.0, 14),
    ];
    for (base, lean, height, frond, seed) in trees {
        let mut rng = Rng::new(seed);
        // The trunk: a curve, wide at the sand and narrowing up, with a
        // little bend; y from the top for the polygons (the scene's height).
        let point = |t: f32| -> Pt {
            let x = base + lean * t * t + 4.0 * (t * 3.0).sin() * (1.0 - t);
            (x, HEIGHT - (2.0 + height * t))
        };
        let steps = 28;
        let mut left = Vec::new();
        let mut right = Vec::new();
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let (x, y) = point(t);
            let half = 3.4 - 1.7 * t;
            left.push((x - half, y));
            right.push((x + half, y));
        }
        right.reverse();
        left.extend(right);
        polys.push(left);
        // The bark's rings: small notches across the trunk.
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let (x, y) = point(t);
            let half = 3.4 - 1.7 * t + 0.7;
            polys.push(crate::art::line((x - half, y), (x + half, y + 0.4), 0.55));
        }
        // The crown.
        let crown = point(1.0);
        polys.push(crate::art::ellipse(crown, 4.2, 3.2, 0.0));
        let fronds = 11;
        for k in 0..fronds {
            let spread = k as f32 / (fronds - 1) as f32;
            // From down left, over the top, to down right.
            let angle = std::f32::consts::PI * (1.08 - 1.16 * spread) + rng.range(-0.12, 0.12);
            let length = frond * rng.range(0.75, 1.1) * (1.0 - 0.25 * (spread - 0.5).abs());
            let droop = rng.range(0.55, 0.95) * (0.6 + (spread - 0.5).abs());
            let along = |t: f32| -> Pt {
                (crown.0 + angle.cos() * length * t, crown.1 - angle.sin() * length * t + droop * length * t * t * 0.9)
            };
            // The rib.
            for i in 0..12 {
                let (a, b) = (along(i as f32 / 12.0), along((i + 1) as f32 / 12.0));
                polys.push(crate::art::line(a, b, 1.5 * (1.0 - i as f32 / 14.0)));
            }
            // The leaflets, on both sides, swept toward the tip and hanging.
            for i in 1..16 {
                let t = i as f32 / 16.0;
                let p = along(t);
                let q = along((t + 0.05).min(1.0));
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let (ux, uy) = (dx / len, dy / len);
                let leaf = 9.0 * (1.0 - t * 0.75) * rng.range(0.8, 1.15);
                for side in [-1.0f32, 1.0] {
                    let (nx, ny) = (-uy * side, ux * side);
                    let tip = (p.0 + (nx * 0.55 + ux * 0.6) * leaf, p.1 + (ny * 0.55 + uy * 0.6) * leaf + leaf * 0.45);
                    polys.push(vec![(p.0 - ux * 0.6, p.1 - uy * 0.6), (p.0 + ux * 0.9, p.1 + uy * 0.9), tip]);
                }
            }
        }
    }
    polys
}

/// The scene, `width` pixels across ([`WIDTH`] points), as tall as its
/// width keeps [`HEIGHT`] in proportion.
pub fn coast(width: usize) -> Canvas {
    let unit = width as f32 / WIDTH;
    let height = (HEIGHT * unit).round().max(1.0) as usize;
    let mut c = Canvas::new(width, height);
    let towers = skyline();

    // Per column of points: the near city's roof (smoothed, for the glow
    // over it) and how much light its windows give (for the water).
    let cols = WIDTH as usize + 1;
    let mut roof = vec![HORIZON; cols];
    for t in towers.iter().filter(|t| t.far < 0.9) {
        for x in t.left.max(0.0) as usize..(t.right.min(WIDTH - 1.0) as usize + 1) {
            roof[x] = roof[x].max(t.roof);
        }
    }
    let reach = 40;
    let glow_roof: Vec<f32> = (0..cols)
        .map(|x| {
            let from = x.saturating_sub(reach);
            let to = (x + reach).min(cols - 1);
            roof[from..=to].iter().sum::<f32>() / (to - from + 1) as f32
        })
        .collect();
    let city = |x: f32| (-((x - WIDTH * 0.57) / (WIDTH * 0.2)).powi(2)).exp();

    let sky_top = rgb(0x07040d);
    let sky_mid = rgb(0x1d0b2e);
    let sky_low = rgb(0x4a1a5e);
    let glow = rgb(0xb24fd6);
    let haze = rgb(0xe07ac8);
    let water_far = rgb(0x24123a);
    let water_near = rgb(0x0a0614);
    let sand_wet = rgb(0x1c1224);
    let sand_dry = rgb(0x2e2130);
    let sand_low = rgb(0x150e18);

    let mut light = vec![0.0f32; cols];
    let mut rng = Rng::new(3);

    // Sky, water and sand, pixel by pixel.
    for py in 0..height {
        let y = HEIGHT - (py as f32 + 0.5) / unit;
        for px in 0..width {
            let x = (px as f32 + 0.5) / unit;
            let col = (x as usize).min(cols - 1);
            let mut colour;
            if y >= HORIZON {
                // The sky: dark above, violet low down, glowing over the city.
                let up = ((y - HORIZON) / (HEIGHT - HORIZON)).clamp(0.0, 1.0);
                colour = if up < 0.45 { mix(sky_low, sky_mid, up / 0.45) } else { mix(sky_mid, sky_top, (up - 0.45) / 0.55) };
                let over = (y - glow_roof[col]).max(0.0);
                let warmth = city(x) * (-over / 26.0).exp() + 0.35 * city(x) * (-(y - HORIZON) / 50.0).exp();
                colour = add(colour, glow, 0.55 * warmth);
                // A thin haze along the horizon.
                colour = add(colour, haze, 0.22 * (-(y - HORIZON) / 3.5).exp() * (0.4 + city(x)));
                // Faint clouds lit from below.
                let cloud = smooth(0.55, 0.85, noise(x / 90.0, y / 14.0) * 0.7 + noise(x / 31.0, y / 6.0) * 0.3);
                colour = add(colour, rgb(0x6a2f80), 0.18 * cloud * (1.0 - up * 0.7) * (0.3 + city(x)));
            } else if y >= SHORE {
                // The water: lighter far out, dark at the sand.
                let out = (y - SHORE) / (HORIZON - SHORE);
                colour = mix(water_near, water_far, out.powf(1.6));
                colour = add(colour, glow, 0.10 * city(x) * out);
            } else {
                // The sand: dry and lit near the water, dark at the edge.
                let up = y / SHORE;
                colour = mix(sand_low, sand_dry, up.powf(0.8));
                if y > SHORE - 5.0 {
                    colour = mix(colour, sand_wet, smooth(SHORE - 5.0, SHORE - 1.5, y));
                }
                let grain = noise(x * 1.7, y * 1.7) - 0.5 + (noise(x * 5.0, y * 5.0) - 0.5) * 0.6;
                colour = add(colour, [1.0, 0.9, 1.0], grain * 0.035);
                colour = add(colour, glow, 0.06 * city(x) * up);
            }
            let d = &mut c.px[py * width + px];
            *d = [colour[0], colour[1], colour[2], 1.0];
        }
    }

    // Stars, high and faint.
    for _ in 0..(WIDTH as usize / 9) {
        let (x, y) = (rng.range(0.0, WIDTH), rng.range(HORIZON + 50.0, HEIGHT));
        let a = rng.range(0.15, 0.6) * (1.0 - city(x) * 0.7);
        dot(&mut c, unit, x, y, rng.range(0.35, 0.7), rgb(0xe8dcff), a);
    }

    // The towers: the far row in the haze, then the city, each with its
    // windows; the light they give is kept by column for the water.
    for t in &towers {
        let body = mix(rgb(0x150b22), rgb(0x3c2152), t.far * 0.8);
        let rim = mix(rgb(0x7a3fa0), rgb(0x9a5bbf), t.far);
        let mut r = Rng::new(t.seed);
        let stepped = t.far < 0.5 && t.roof - HORIZON > 34.0 && r.chance(0.45);
        if stepped {
            let inset = (t.right - t.left) * r.range(0.15, 0.3);
            let step = t.roof - r.range(6.0, 12.0);
            rect(&mut c, unit, t.left, t.right, HORIZON, step, body, 1.0);
            rect(&mut c, unit, t.left, t.right, step - 0.8, step, rim, 0.4);
            rect(&mut c, unit, t.left + inset, t.right - inset, step, t.roof, body, 1.0);
            rect(&mut c, unit, t.left + inset, t.right - inset, t.roof - 0.8, t.roof, rim, 0.55);
        } else {
            rect(&mut c, unit, t.left, t.right, HORIZON, t.roof, body, 1.0);
            rect(&mut c, unit, t.left, t.right, t.roof - 0.8, t.roof, rim, 0.55 - 0.3 * t.far);
        }
        if t.spire > 0.0 {
            let mid = (t.left + t.right) / 2.0;
            rect(&mut c, unit, mid - 0.6, mid + 0.6, t.roof, t.roof + t.spire, body, 1.0);
            dot(&mut c, unit, mid, t.roof + t.spire + 0.4, 0.9, rgb(0xff4060), 0.9);
        }
        if let Some(neon) = t.neon {
            let n = rgb(neon);
            let x = if r.chance(0.5) { t.left + 0.6 } else { t.right - 0.6 };
            rect(&mut c, unit, x - 0.45, x + 0.45, HORIZON + 2.0, t.roof - 1.0, n, 0.85);
            glow_rect(&mut c, unit, x, HORIZON + 2.0, t.roof - 1.0, 4.0, n, 0.35);
            let at = x as usize;
            for col in at.saturating_sub(1)..(at + 2).min(cols - 1) {
                light[col] += 1.4;
            }
        }
        // The windows: rows and columns of small panes, a few lit.
        let lit_share = if t.far > 0.9 { r.range(0.04, 0.14) } else { r.range(0.06, 0.42) };
        let stepped_top = if stepped { t.roof - 12.0 } else { t.roof };
        let mut y = HORIZON + 3.0;
        while y + 1.6 < stepped_top - 2.0 {
            let floor = if r.chance(0.12) { 2.5 } else if r.chance(0.15) { 0.1 } else { 1.0 };
            let mut x = t.left + 1.8;
            while x + 1.2 < t.right - 1.4 {
                if r.chance((lit_share * floor).min(0.95)) {
                    let tone = [0xffd7a0, 0xf2b4ff, 0xbfc8ff, 0xffe9c8][(r.next() % 4) as usize];
                    let a = r.range(0.45, 0.95) * (1.0 - t.far * 0.6);
                    rect(&mut c, unit, x, x + 1.2, y, y + 1.4, rgb(tone), a);
                    if let Some(l) = light.get_mut(x as usize) {
                        *l += a * 0.35;
                    }
                }
                x += 3.0;
            }
            y += 3.4;
        }
    }

    // The city's light in the water: broken streaks under each column,
    // fading toward the shore.
    let reflect = rgb(0xd88cff);
    let warm = rgb(0xffc89a);
    for py in 0..height {
        let y = HEIGHT - (py as f32 + 0.5) / unit;
        if !(SHORE..HORIZON).contains(&y) {
            continue;
        }
        let down = (HORIZON - y) / (HORIZON - SHORE);
        for px in 0..width {
            let x = (px as f32 + 0.5) / unit;
            let col = (x as usize).min(cols - 1);
            let from = col.saturating_sub(2);
            let to = (col + 2).min(cols - 1);
            let l = light[from..=to].iter().sum::<f32>() / 5.0 + 0.25 * city(x);
            if l <= 0.0 {
                continue;
            }
            // Ripples: short bright dashes across, more broken nearer.
            let wave = noise(x / (2.0 + 6.0 * (1.0 - down)), y * 1.4 + noise(x / 40.0, y / 3.0) * 4.0);
            let streak = smooth(0.38 + 0.15 * down, 0.85, wave);
            let a = (l.min(2.0) * streak * (1.0 - down * 0.7)).min(1.0) * 0.8;
            let tone = mix(reflect, warm, noise(x / 7.0, 3.0) * 0.6);
            blend(&mut c.px[py * width + px], tone, a);
        }
    }

    // The surf: a bright line along the shore and a fainter one behind it.
    for (at, a, w) in [(SHORE, 0.65, 0.9), (SHORE + 3.2, 0.25, 0.7), (SHORE + 7.5, 0.12, 0.6)] {
        for px in 0..width {
            let x = (px as f32 + 0.5) / unit;
            let y0 = at + 1.2 * (x / 37.0).sin() + 1.6 * (noise(x / 23.0, at) - 0.5);
            let foam = smooth(0.25, 0.75, noise(x / 9.0, at * 3.0));
            let alpha = a * (0.35 + 0.65 * foam) * (0.5 + 0.5 * city(x) + 0.3);
            vertical_line(&mut c, unit, px, y0, w, rgb(0xe6cfff), alpha);
        }
    }

    // The palms, black against it all, rimmed in the city's violet from
    // above, with a faint glow around them.
    let polys: Vec<Vec<Pt>> = palms().iter().map(|p| p.iter().map(|&(x, y)| (x * unit, y * unit)).collect()).collect();
    let palm = fill(&polys, width, height);
    let below = shift(&palm, 0.0, 1.1 * unit);
    let rim_mask = crate::art::Mask { w: width, h: height, a: palm.a.iter().zip(&below.a).map(|(a, b)| (a - b).max(0.0)).collect() };
    let dark = rgb(0x050208);
    c.paint(Some(&palm), None, 1.0, |_, _| [dark[0], dark[1], dark[2], 1.0]);
    let rim = rgb(0xa45ee6);
    c.paint(Some(&rim_mask), None, 0.6, |x, _| {
        let k = 0.6 + 0.4 * city(x / unit);
        [rim[0], rim[1], rim[2], k]
    });

    // A darker top and sides, so the bar's edges sit quietly.
    for py in 0..height {
        let y = HEIGHT - (py as f32 + 0.5) / unit;
        for px in 0..width {
            let x = (px as f32 + 0.5) / unit;
            let edge = (x / WIDTH - 0.5).abs() * 2.0;
            let dim = 0.35 * smooth(HEIGHT - 30.0, HEIGHT, y) + 0.25 * smooth(0.55, 1.0, edge);
            let d = &mut c.px[py * width + px];
            for k in 0..3 {
                d[k] *= 1.0 - dim;
            }
        }
    }
    c
}

/// `colour` over the pixel at opacity `a` (the pixel is opaque).
fn blend(d: &mut [f32; 4], colour: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    for k in 0..3 {
        d[k] = colour[k] * a + d[k] * (1.0 - a);
    }
}

/// A box from `x0` to `x1` and from `y0` up to `y1` (points), its edges
/// covering pixels in part.
fn rect(c: &mut Canvas, unit: f32, x0: f32, x1: f32, y0: f32, y1: f32, colour: [f32; 3], a: f32) {
    let (px0, px1) = (x0 * unit, x1 * unit);
    let (py0, py1) = ((HEIGHT - y1) * unit, (HEIGHT - y0) * unit);
    let (w, h) = (c.w as i64, c.h as i64);
    for py in (py0.floor() as i64).max(0)..(py1.ceil() as i64).min(h) {
        let cy = (py1.min(py as f32 + 1.0) - py0.max(py as f32)).clamp(0.0, 1.0);
        for px in (px0.floor() as i64).max(0)..(px1.ceil() as i64).min(w) {
            let cx = (px1.min(px as f32 + 1.0) - px0.max(px as f32)).clamp(0.0, 1.0);
            blend(&mut c.px[py as usize * c.w + px as usize], colour, a * cx * cy);
        }
    }
}

/// A soft round light at (`x`, `y`) points, `r` points across.
fn dot(c: &mut Canvas, unit: f32, x: f32, y: f32, r: f32, colour: [f32; 3], a: f32) {
    let (cx, cy, rr) = (x * unit, (HEIGHT - y) * unit, (r * unit).max(0.6));
    let reach = (rr * 2.0).ceil() as i64 + 1;
    for py in (cy as i64 - reach).max(0)..(cy as i64 + reach).min(c.h as i64) {
        for px in (cx as i64 - reach).max(0)..(cx as i64 + reach).min(c.w as i64) {
            let d = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
            let k = (-(d * d) / (rr * rr)).exp();
            blend(&mut c.px[py as usize * c.w + px as usize], colour, a * k);
        }
    }
}

/// The glow either side of a neon edge at `x`, from `y0` up to `y1`.
fn glow_rect(c: &mut Canvas, unit: f32, x: f32, y0: f32, y1: f32, spread: f32, colour: [f32; 3], a: f32) {
    let (px0, px1) = (((x - spread * 2.0) * unit).max(0.0) as usize, (((x + spread * 2.0) * unit) as usize).min(c.w));
    let (py0, py1) = ((((HEIGHT - y1) * unit).max(0.0)) as usize, (((HEIGHT - y0) * unit) as usize).min(c.h));
    for py in py0..py1 {
        for px in px0..px1 {
            let d = ((px as f32 + 0.5) / unit - x).abs();
            blend(&mut c.px[py * c.w + px], colour, a * (-(d * d) / (spread * spread)).exp());
        }
    }
}

/// A thin line across at `y` points in the pixel column `px`.
fn vertical_line(c: &mut Canvas, unit: f32, px: usize, y: f32, width: f32, colour: [f32; 3], a: f32) {
    let centre = (HEIGHT - y) * unit;
    let half = (width * unit / 2.0).max(0.5);
    for py in ((centre - half - 1.0).max(0.0) as usize)..((centre + half + 1.0) as usize).min(c.h) {
        let d = (py as f32 + 0.5 - centre).abs();
        let k = (half + 0.5 - d).clamp(0.0, 1.0);
        blend(&mut c.px[py * c.w + px], colour, a * k);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_scene_is_painted_whole_and_dark_enough_for_the_lettering() {
        let c = super::coast(520);
        assert_eq!((c.w, c.h), (520, 30));
        assert!(c.px.iter().all(|p| p[3] > 0.99), "opaque everywhere");
        let mean = c.px.iter().map(|p| (p[0] + p[1] + p[2]) / 3.0).sum::<f32>() / c.px.len() as f32;
        assert!(mean < 0.25, "a night scene: mean {mean}");
    }

    /// Writes the scene as a picture to look at (`VIBE_BANNER_PNG` names
    /// the file; `VIBE_BANNER_CROP` the points across shown, from the
    /// middle). A plain PNG with stored, uncompressed blocks.
    #[test]
    #[ignore = "writes a file; run by hand"]
    fn the_scene_as_a_picture() {
        let Ok(path) = std::env::var("VIBE_BANNER_PNG") else { return };
        let unit = 2.0;
        let c = super::coast((super::WIDTH * unit) as usize);
        let across = std::env::var("VIBE_BANNER_CROP").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(super::WIDTH);
        let w = ((across * unit) as usize).min(c.w);
        let x0 = (c.w - w) / 2;
        let rgba = c.rgba8();
        let mut raw = Vec::with_capacity((w * 4 + 1) * c.h);
        for y in 0..c.h {
            raw.push(0);
            raw.extend_from_slice(&rgba[(y * c.w + x0) * 4..(y * c.w + x0 + w) * 4]);
        }
        fn crc(data: &[u8]) -> u32 {
            let mut c = 0xffff_ffffu32;
            for &b in data {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut body = kind.to_vec();
            body.extend_from_slice(data);
            out.extend_from_slice(&body);
            out.extend_from_slice(&crc(&body).to_be_bytes());
        }
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (i, b) in blocks.iter().enumerate() {
            z.push(u8::from(i + 1 == blocks.len()));
            z.extend_from_slice(&(b.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
            z.extend_from_slice(b);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &v in &raw {
            a = (a + u32::from(v)) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut head = Vec::new();
        head.extend_from_slice(&(w as u32).to_be_bytes());
        head.extend_from_slice(&(c.h as u32).to_be_bytes());
        head.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut png, b"IHDR", &head);
        chunk(&mut png, b"IDAT", &z);
        chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png).expect("written");
    }
}
