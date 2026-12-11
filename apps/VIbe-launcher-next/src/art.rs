//! The launcher's pictures, drawn by code, so the repository holds no picture
//! files (its asset policy allows text only):
//!
//! - the logo, a calligraphic V in obsidian glass (a bevelled rim, faceted
//!   dark glass, an iridescent sheen and white specular streaks), for the
//!   program's icon (`build.rs`), its window and the start-up splash;
//! - the lettering of the top bar ("VIbe Launcher", "Library", "Settings"): a
//!   slanted broad nib swept along hand-set letter skeletons, thick where a
//!   stroke runs across the nib and hairline along it, in the same glass;
//! - the sharpened glass underline beneath the chosen tab;
//! - the slab "VIbe" beneath the logo on the splash.
//!
//! Plain std only: `build.rs` draws the icon with this same file. Letter
//! shapes are in units of 1/1000 em with y up from the baseline; the logo's
//! are in a 512 box with y down, as SVG has them. Colours are blended as SVG
//! renderers blend them (sRGB values, premultiplied).

#![allow(dead_code)] // build.rs uses the logo only
#![allow(clippy::needless_range_loop)] // pixel loops read best indexed

/// A point.
pub type Pt = (f32, f32);

/// How much of each pixel a shape covers, 0 to 1.
#[derive(Clone)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub a: Vec<f32>,
}

impl Mask {
    fn at(&self, x: i64, y: i64) -> f32 {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            0.0
        } else {
            self.a[y as usize * self.w + x as usize]
        }
    }

    /// The box around what is covered (left, top, right, bottom), in pixels;
    /// the whole mask when nothing is.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let (mut l, mut t, mut r, mut b) = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.a[y * self.w + x] > 0.01 {
                    l = l.min(x);
                    t = t.min(y);
                    r = r.max(x + 1);
                    b = b.max(y + 1);
                }
            }
        }
        if r <= l { (0.0, 0.0, self.w as f32, self.h as f32) } else { (l as f32, t as f32, r as f32, b as f32) }
    }
}

/// A picture: premultiplied RGBA, 0 to 1 a channel.
#[derive(Clone)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; w * h] }
    }

    /// Paints `color` (straight RGB and an opacity, asked at each pixel's
    /// centre) where `cover` covers, inside `clip`, at `opacity`.
    pub fn paint(&mut self, cover: Option<&Mask>, clip: Option<&Mask>, opacity: f32, color: impl Fn(f32, f32) -> [f32; 4]) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let mut a = opacity;
                if let Some(m) = cover {
                    a *= m.a[i];
                }
                if let Some(c) = clip {
                    a *= c.a[i];
                }
                if a <= 0.0 {
                    continue;
                }
                let c = color(x as f32 + 0.5, y as f32 + 0.5);
                let a = (a * c[3]).min(1.0);
                if a <= 0.0 {
                    continue;
                }
                let d = &mut self.px[i];
                for k in 0..3 {
                    d[k] = c[k] * a + d[k] * (1.0 - a);
                }
                d[3] = a + d[3] * (1.0 - a);
            }
        }
    }

    /// `top` drawn over this picture with its top left corner at (`x`, `y`).
    pub fn draw(&mut self, top: &Canvas, x: i64, y: i64) {
        for ty in 0..top.h {
            let cy = y + ty as i64;
            if cy < 0 || cy >= self.h as i64 {
                continue;
            }
            for tx in 0..top.w {
                let cx = x + tx as i64;
                if cx < 0 || cx >= self.w as i64 {
                    continue;
                }
                let s = top.px[ty * top.w + tx];
                let d = &mut self.px[cy as usize * self.w + cx as usize];
                for k in 0..4 {
                    d[k] = s[k] + d[k] * (1.0 - s[3]);
                }
            }
        }
    }

    /// Straight (not premultiplied) RGBA bytes, row by row from the top.
    pub fn rgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            let a = p[3].clamp(0.0, 1.0);
            let un = |c: f32| if a > 0.0 { byte(c / a) } else { 0 };
            out.extend_from_slice(&[un(p[0]), un(p[1]), un(p[2]), byte(a)]);
        }
        out
    }

    /// Premultiplied RGBA bytes, row by row from the top.
    pub fn premultiplied_rgba8(&self) -> Vec<u8> {
        self.px.iter().flat_map(|p| [byte(p[0]), byte(p[1]), byte(p[2]), byte(p[3])]).collect()
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The coverage of the union of `polys` (each filled by the nonzero rule, so
/// a polygon whose inner ring runs the other way has a hole), `w` by `h`
/// pixels: five rows of samples a pixel, exact across each row.
pub fn fill(polys: &[Vec<Pt>], w: usize, h: usize) -> Mask {
    const SUB: usize = 5;
    struct Edge {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        poly: u32,
        dir: i8,
    }
    let mut edges = Vec::new();
    // The edges each pixel row meets.
    let mut rows: Vec<Vec<u32>> = vec![Vec::new(); h];
    for (n, p) in polys.iter().enumerate() {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if a.1 == b.1 || !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) {
                continue;
            }
            let (dir, (x0, y0), (x1, y1)) = if a.1 < b.1 { (1, a, b) } else { (-1, b, a) };
            let first = y0.max(0.0).floor() as usize;
            let last = (y1.max(0.0).ceil() as usize).min(h);
            if first >= last {
                continue;
            }
            let id = edges.len() as u32;
            edges.push(Edge { x0, y0, x1, y1, poly: n as u32, dir });
            for r in &mut rows[first..last] {
                r.push(id);
            }
        }
    }
    let mut a = vec![0.0f32; w * h];
    let mut acc = vec![0.0f32; w + 1];
    let mut hits: Vec<(u32, f32, i8)> = Vec::new();
    let mut spans: Vec<(f32, f32)> = Vec::new();
    for r in 0..h {
        if rows[r].is_empty() {
            continue;
        }
        acc.fill(0.0);
        for s in 0..SUB {
            let y = r as f32 + (s as f32 + 0.5) / SUB as f32;
            hits.clear();
            for &id in &rows[r] {
                let e = &edges[id as usize];
                if y >= e.y0 && y < e.y1 {
                    hits.push((e.poly, e.x0 + (y - e.y0) / (e.y1 - e.y0) * (e.x1 - e.x0), e.dir));
                }
            }
            if hits.len() < 2 {
                continue;
            }
            hits.sort_by(|p, q| p.0.cmp(&q.0).then(p.1.total_cmp(&q.1)));
            spans.clear();
            let mut wind = 0i32;
            for k in 0..hits.len() {
                if k > 0 && hits[k].0 != hits[k - 1].0 {
                    wind = 0;
                }
                wind += i32::from(hits[k].2);
                if wind != 0 && k + 1 < hits.len() && hits[k + 1].0 == hits[k].0 {
                    spans.push((hits[k].1, hits[k + 1].1));
                }
            }
            if spans.is_empty() {
                continue;
            }
            spans.sort_by(|p, q| p.0.total_cmp(&q.0));
            let (mut from, mut to) = spans[0];
            for &(x0, x1) in &spans[1..] {
                if x0 <= to {
                    to = to.max(x1);
                } else {
                    cover(&mut acc, from, to, w);
                    (from, to) = (x0, x1);
                }
            }
            cover(&mut acc, from, to, w);
        }
        for x in 0..w {
            a[r * w + x] = (acc[x] / SUB as f32).min(1.0);
        }
    }
    Mask { w, h, a }
}

/// Adds the span `x0..x1` of one row of samples to the pixels it crosses.
fn cover(acc: &mut [f32], x0: f32, x1: f32, w: usize) {
    let (x0, x1) = (x0.max(0.0), x1.min(w as f32));
    if x1 <= x0 {
        return;
    }
    for i in x0 as usize..(x1.ceil() as usize).min(w) {
        acc[i] += (x1.min(i as f32 + 1.0) - x0.max(i as f32)).max(0.0);
    }
}

/// A Gaussian blur of `sigma` pixels.
pub fn blur(m: &Mask, sigma: f32) -> Mask {
    if sigma < 0.3 {
        return m.clone();
    }
    let r = (sigma * 3.0).ceil() as i64;
    let k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = k.iter().sum();
    let k: Vec<f32> = k.iter().map(|v| v / sum).collect();
    let (w, h) = (m.w, m.h);
    let mut across = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for (j, kv) in k.iter().enumerate() {
                s += m.at(x as i64 + j as i64 - r, y as i64) * kv;
            }
            across[y * w + x] = s;
        }
    }
    let across = Mask { w, h, a: across };
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for (j, kv) in k.iter().enumerate() {
                s += across.at(x as i64, y as i64 + j as i64 - r) * kv;
            }
            out[y * w + x] = s;
        }
    }
    Mask { w, h, a: out }
}

/// The shape grown by `r` pixels on every side (a round pen), its new edge
/// soft.
pub fn dilate(m: &Mask, r: f32) -> Mask {
    let reach = r.ceil() as i64 + 1;
    let mut offsets = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            // A covered pixel reaches half a pixel past its centre, and so
            // does the pixel it covers: `r` + 1 between the two centres.
            let weight = (r + 1.0 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
            if weight > 0.0 {
                offsets.push((dx, dy, weight));
            }
        }
    }
    let mut out = vec![0.0f32; m.w * m.h];
    for y in 0..m.h {
        for x in 0..m.w {
            let mut best = 0.0f32;
            for &(dx, dy, weight) in &offsets {
                best = best.max(m.at(x as i64 + dx, y as i64 + dy) * weight);
                if best >= 1.0 {
                    break;
                }
            }
            out[y * m.w + x] = best;
        }
    }
    Mask { w: m.w, h: m.h, a: out }
}

/// The shape moved by (`dx`, `dy`) pixels.
pub fn shift(m: &Mask, dx: f32, dy: f32) -> Mask {
    let (fx, fy) = (dx.floor(), dy.floor());
    let (tx, ty) = (dx - fx, dy - fy);
    let mut out = vec![0.0f32; m.w * m.h];
    for y in 0..m.h {
        for x in 0..m.w {
            let (i, j) = (x as i64 - fx as i64, y as i64 - fy as i64);
            out[y * m.w + x] = (1.0 - tx) * (1.0 - ty) * m.at(i, j)
                + tx * (1.0 - ty) * m.at(i - 1, j)
                + (1.0 - tx) * ty * m.at(i, j - 1)
                + tx * ty * m.at(i - 1, j - 1);
        }
    }
    Mask { w: m.w, h: m.h, a: out }
}

/// A colour as straight RGB, 0 to 1, with an opacity.
fn rgba(c: u32, opacity: f32) -> [f32; 4] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, opacity]
}

/// A gradient's stops: where (0 to 1), the colour and its opacity.
type Stops = [(f32, u32, f32)];

/// The colour at `t` along a gradient.
fn ramp(stops: &Stops, t: f32) -> [f32; 4] {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let first = stops[0];
    if t <= first.0 {
        return rgba(first.1, first.2);
    }
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b.0 {
            let f = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1.0 };
            let (ca, cb) = (rgba(a.1, a.2), rgba(b.1, b.2));
            return [0, 1, 2, 3].map(|k| ca[k] + (cb[k] - ca[k]) * f);
        }
    }
    let last = stops[stops.len() - 1];
    rgba(last.1, last.2)
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The polygons of an SVG path (`M`, `L`, `C` and `Z`, absolute), each cubic
/// curve as 16 straight lines.
pub fn path(d: &str) -> Vec<Vec<Pt>> {
    let mut spaced = String::with_capacity(d.len() + 16);
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            spaced.push(' ');
            spaced.push(ch);
            spaced.push(' ');
        } else if ch == ',' {
            spaced.push(' ');
        } else {
            spaced.push(ch);
        }
    }
    let mut polys = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut cmd = 'M';
    let mut nums: Vec<f32> = Vec::new();
    for tok in spaced.split_whitespace() {
        if let Some(c) = tok.chars().next().filter(char::is_ascii_alphabetic) {
            cmd = c.to_ascii_uppercase();
            nums.clear();
            if cmd == 'Z' && cur.len() > 2 {
                polys.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let Ok(v) = tok.parse::<f32>() else { continue };
        nums.push(v);
        match (cmd, nums.len()) {
            ('M', 2) => {
                if cur.len() > 2 {
                    polys.push(std::mem::take(&mut cur));
                }
                cur.clear();
                cur.push((nums[0], nums[1]));
                nums.clear();
                cmd = 'L';
            }
            ('L', 2) => {
                cur.push((nums[0], nums[1]));
                nums.clear();
            }
            ('C', 6) => {
                let p0 = cur.last().copied().unwrap_or((nums[0], nums[1]));
                let (p1, p2, p3) = ((nums[0], nums[1]), (nums[2], nums[3]), (nums[4], nums[5]));
                for k in 1..=16 {
                    let t = k as f32 / 16.0;
                    let u = 1.0 - t;
                    let (a, b, c, e) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    cur.push((a * p0.0 + b * p1.0 + c * p2.0 + e * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + e * p3.1));
                }
                nums.clear();
            }
            _ => {}
        }
    }
    if cur.len() > 2 {
        polys.push(cur);
    }
    polys
}

/// A straight line `width` wide, as a polygon.
pub fn line(a: Pt, b: Pt, width: f32) -> Vec<Pt> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]
}

/// An ellipse turned by `turn` degrees, as a polygon.
pub fn ellipse(c: Pt, rx: f32, ry: f32, turn: f32) -> Vec<Pt> {
    let (s, k) = turn.to_radians().sin_cos();
    (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * std::f32::consts::TAU;
            let (x, y) = (rx * t.cos(), ry * t.sin());
            (c.0 + x * k - y * s, c.1 + x * s + y * k)
        })
        .collect()
}

fn scaled(polys: &[Vec<Pt>], s: f32) -> Vec<Vec<Pt>> {
    polys.iter().map(|p| p.iter().map(|&(x, y)| (x * s, y * s)).collect()).collect()
}

/// The box around polygons (left, top, right, bottom).
fn poly_bounds(polys: &[Vec<Pt>]) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in polys.iter().flatten() {
        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    }
    b
}

/// A small fixed random sequence (xorshift), so each word's facets are
/// the same at every start.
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
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

// ---- The logo ----

/// The V: a thick down-stroke and a thin up-stroke, each with a flat serif
/// at its top, meeting in a point (512 box, y down).
const V_THICK: &str = "M 40 60 L 200 60 L 200 76 C 176 80, 168 92, 176 116 L 286 418 L 262 470 L 248 470 L 112 120 C 100 92, 84 80, 40 76 Z";
const V_THIN: &str = "M 254 466 L 396 98 C 392 86, 380 78, 352 76 L 352 60 L 476 60 L 476 76 C 452 78, 436 86, 428 104 L 278 470 Z";

/// The facets of the dark glass: shades of near black, each a little apart.
const FACETS: &[(&str, u32, f32)] = &[
    ("M 150 40 L 330 40 L 300 180 L 200 150 Z", 0x1c1a22, 0.95),
    ("M 300 180 L 330 40 L 420 60 L 420 300 Z", 0x060608, 0.95),
    ("M 200 150 L 300 180 L 330 330 L 230 300 Z", 0x141218, 0.9),
    ("M 300 180 L 420 300 L 400 420 L 330 330 Z", 0x0d0c10, 0.95),
    ("M 60 300 L 230 300 L 200 470 L 60 470 Z", 0x050507, 0.95),
    ("M 230 300 L 330 330 L 300 470 L 200 470 Z", 0x17151c, 0.9),
    ("M 330 330 L 400 420 L 490 470 L 300 470 Z", 0x08080b, 0.95),
    ("M 60 120 L 200 150 L 230 300 L 60 300 Z", 0x100f14, 0.9),
    ("M 20 30 L 150 40 L 200 150 L 60 120 Z", 0x121016, 0.9),
    ("M 420 60 L 500 50 L 500 300 L 420 300 Z", 0x0a090d, 0.95),
];

/// Fracture ridges along the facets' edges, catching light.
const RIDGES: &[&[Pt]] = &[
    &[(200.0, 150.0), (300.0, 180.0), (330.0, 330.0), (400.0, 420.0)],
    &[(300.0, 180.0), (330.0, 40.0)],
    &[(230.0, 300.0), (330.0, 330.0)],
    &[(230.0, 300.0), (200.0, 470.0)],
    &[(200.0, 150.0), (230.0, 300.0)],
    &[(300.0, 180.0), (420.0, 300.0)],
];

/// The curved reflection down the thick stroke, from its serif.
const V_STREAK: &str = "M 64 70 C 108 64, 130 82, 140 112 L 254 412 L 245 416 L 131 116 C 121 92, 102 78, 64 76 Z";

const DEPTH_LOGO: &Stops = &[(0.0, 0x26232e, 1.0), (0.45, 0x0b0a0e, 1.0), (1.0, 0x020203, 1.0)];
const IRID_LOGO: &Stops =
    &[(0.0, 0x5b3cc4, 0.0), (0.35, 0x3f6fd8, 0.10), (0.5, 0x2fb3a6, 0.08), (0.65, 0xc0569e, 0.09), (1.0, 0x5b3cc4, 0.0)];
const SPEC: &Stops = &[(0.0, 0xffffff, 0.0), (0.5, 0xffffff, 0.95), (1.0, 0xffffff, 0.0)];

/// The obsidian's fracture lines glowing red, as embers seen through the
/// glass: a wide dim glow, a near bright one and a hot core, all inside
/// `inside`. `sigma`: the near glow's spread in pixels.
fn glow_lines(c: &mut Canvas, lines: &Mask, inside: &Mask, sigma: f32, strength: f32) {
    let wide = blur(lines, sigma * 3.0);
    let near = blur(lines, sigma);
    // Spread wide, then made brighter: a blur alone thins the glow out.
    let lift = |m: &Mask, k: f32| Mask { w: m.w, h: m.h, a: m.a.iter().map(|v| (v * k).min(1.0)).collect() };
    c.paint(Some(&lift(&wide, 3.0)), Some(inside), 0.7 * strength, |_, _| rgba(0xb00018, 1.0));
    c.paint(Some(&lift(&near, 2.2)), Some(inside), 1.0 * strength, |_, _| rgba(0xff2418, 1.0));
    c.paint(Some(lines), Some(inside), 1.0 * strength, |_, _| rgba(0xffc4a8, 1.0));
}

/// The logo, `size` pixels square, on nothing.
pub fn logo(size: usize) -> Canvas {
    let s = size as f32 / 512.0;
    let n = size as f32;
    let mut shape = path(V_THICK);
    shape.extend(path(V_THIN));
    let mask = fill(&scaled(&shape, s), size, size);
    let (_, top, _, bottom) = mask.bounds();
    let mut c = Canvas::new(size, size);
    // A faint violet aura, so the dark glass reads on dark backgrounds.
    c.paint(Some(&blur(&mask, 7.0 * s)), None, 0.28, |_, _| rgba(0x8a7fb0, 1.0));
    // The bevelled rim, lit from above.
    let rim: &Stops = &[(0.0, 0xb9b2cf, 1.0), (0.35, 0x4a4558, 1.0), (1.0, 0x1a181f, 1.0)];
    c.paint(Some(&dilate(&mask, 3.5 * s)), None, 1.0, |_, y| ramp(rim, (y - top) / (bottom - top)));
    // Inside: the glass's depth, its facets and ridges, the rainbow sheen.
    c.paint(None, Some(&mask), 1.0, |x, y| {
        let (dx, dy) = (x / n - 0.42, y / n - 0.3);
        ramp(DEPTH_LOGO, (dx * dx + dy * dy).sqrt() / 0.8)
    });
    for &(d, shade, opacity) in FACETS {
        let m = fill(&scaled(&path(d), s), size, size);
        c.paint(Some(&m), Some(&mask), opacity, |_, _| rgba(shade, 1.0));
    }
    let ridges: Vec<Vec<Pt>> = RIDGES
        .iter()
        .flat_map(|r| r.windows(2).map(|p| line((p[0].0 * s, p[0].1 * s), (p[1].0 * s, p[1].1 * s), (2.6 * s).max(0.8))))
        .collect();
    c.paint(None, Some(&mask), 1.0, |x, y| ramp(IRID_LOGO, (x / n + y / n) / 2.0));
    glow_lines(&mut c, &fill(&ridges, size, size), &mask, (5.0 * s).max(0.8), 1.0);
    // The specular reflections: down the thick stroke, along the thin one,
    // and a glint on each serif.
    let soft = 2.2 * s;
    let streak = scaled(&path(V_STREAK), s);
    let (l, _, r, _) = poly_bounds(&streak);
    c.paint(Some(&blur(&fill(&streak, size, size), soft)), Some(&mask), 1.0, |x, _| ramp(SPEC, (x - l) / (r - l)));
    let thin = vec![line((404.0 * s, 112.0 * s), (282.0 * s, 436.0 * s), 3.0 * s)];
    c.paint(Some(&blur(&fill(&thin, size, size), soft)), Some(&mask), 0.35, |_, _| WHITE);
    let glints = vec![ellipse((118.0 * s, 67.0 * s), 34.0 * s, 5.0 * s, 0.0), ellipse((416.0 * s, 67.0 * s), 26.0 * s, 4.0 * s, 0.0)];
    c.paint(Some(&blur(&fill(&glints, size, size), soft)), Some(&mask), 0.8, |_, _| WHITE);
    c
}

// ---- The lettering ----

/// A broad nib: its width and thickness (em/1000) and its slant.
#[derive(Clone, Copy)]
struct Nib {
    len: f32,
    thick: f32,
    angle: f32,
}

/// The pen the letters are written with: slanted 28 degrees.
const PEN: Nib = Nib { len: 112.0, thick: 7.0, angle: 28.0 * std::f32::consts::PI / 180.0 };

/// Points on a curve through each stroke's points, this many between two.
const SAMPLES: usize = 14;

/// Points along a Catmull-Rom spline through `points`.
fn catmull(points: &[Pt]) -> Vec<Pt> {
    let n = SAMPLES;
    if points.len() < 3 {
        let (a, b) = (points[0], points[points.len() - 1]);
        return (0..=n).map(|t| (a.0 + (b.0 - a.0) * t as f32 / n as f32, a.1 + (b.1 - a.1) * t as f32 / n as f32)).collect();
    }
    let mut pts = vec![points[0]];
    pts.extend_from_slice(points);
    pts.push(points[points.len() - 1]);
    let mut out = Vec::new();
    for i in 1..pts.len() - 2 {
        let (p0, p1, p2, p3) = (pts[i - 1], pts[i], pts[i + 1], pts[i + 2]);
        for k in 0..n {
            let t = k as f32 / n as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// The nib's outline at `p`, `scale` of its width.
fn nib(p: Pt, scale: f32, pen: Nib) -> [Pt; 4] {
    let (sin, cos) = pen.angle.sin_cos();
    let (dx, dy) = (cos * pen.len * scale / 2.0, sin * pen.len * scale / 2.0);
    let (nx, ny) = (-sin * pen.thick / 2.0, cos * pen.thick / 2.0);
    let (x, y) = p;
    [(x - dx - nx, y - dy - ny), (x + dx - nx, y + dy - ny), (x + dx + nx, y + dy + ny), (x - dx + nx, y - dy + ny)]
}

/// The nib swept along a stroke, as pieces whose union is the stroke.
/// `taper`: the nib's scale at the start and the end, for tapered entries
/// and exits.
fn sweep(stroke: &[Pt], taper: Option<(f32, f32)>, pen: Nib) -> Vec<Vec<Pt>> {
    let pts = catmull(stroke);
    let n = pts.len();
    let scale = |i: usize| taper.map_or(1.0, |(a, b)| a + (b - a) * i as f32 / (n - 1) as f32);
    let mut polys = Vec::with_capacity(n * 5);
    for i in 0..n - 1 {
        let [a0, b0, c0, d0] = nib(pts[i], scale(i), pen);
        let [a1, b1, c1, d1] = nib(pts[i + 1], scale(i + 1), pen);
        // The hull of the two nib positions, side by side, and the nib itself.
        polys.push(vec![a0, b0, b1, a1]);
        polys.push(vec![d0, c0, c1, d1]);
        polys.push(vec![a0, d0, d1, a1]);
        polys.push(vec![b0, c0, c1, b1]);
        polys.push(vec![a0, b0, c0, d0]);
    }
    polys.push(nib(pts[n - 1], scale(n - 1), pen).to_vec());
    polys
}

/// A glyph's strokes: the points of each, and its taper if it has one.
type Strokes = &'static [(&'static [Pt], Option<(f32, f32)>)];

/// A letter: its advance width and its strokes (em/1000, y up). Capitals
/// are 700 tall, the small letters 470, ascenders 760.
fn glyph(c: char) -> Option<(f32, Strokes)> {
    Some(match c {
        ' ' => (240.0, &[]),
        'A' => (
            700.0,
            &[
                (&[(40.0, 0.0), (180.0, 330.0), (330.0, 720.0)], Some((0.35, 0.6))),
                (&[(330.0, 720.0), (460.0, 360.0), (600.0, 20.0), (660.0, 0.0)], None),
                (&[(120.0, 250.0), (330.0, 280.0), (560.0, 300.0)], Some((0.5, 0.25))),
                (&[(0.0, 10.0), (60.0, 0.0), (120.0, 6.0)], Some((0.25, 0.1))),
                (&[(560.0, 6.0), (640.0, 0.0), (700.0, 12.0)], Some((0.1, 0.3))),
            ],
        ),
        'B' => (
            600.0,
            &[
                (&[(130.0, 700.0), (130.0, 350.0), (130.0, 0.0)], None),
                (&[(130.0, 690.0), (290.0, 712.0), (420.0, 670.0), (465.0, 540.0), (410.0, 420.0), (290.0, 368.0), (130.0, 372.0)], None),
                (&[(130.0, 372.0), (320.0, 378.0), (470.0, 310.0), (520.0, 180.0), (460.0, 50.0), (300.0, -6.0), (130.0, 10.0)], None),
                (&[(40.0, 700.0), (130.0, 704.0)], Some((0.3, 0.1))),
                (&[(40.0, 0.0), (130.0, 4.0)], Some((0.3, 0.1))),
            ],
        ),
        // The logo's letter: the thick stroke down, the thin one up, a flag at the top.
        'V' => (
            700.0,
            &[
                (&[(90.0, 700.0), (200.0, 380.0), (330.0, 10.0), (350.0, 0.0)], None),
                (&[(350.0, 0.0), (470.0, 330.0), (600.0, 690.0), (660.0, 710.0)], Some((0.6, 0.35))),
                (&[(20.0, 690.0), (90.0, 700.0), (150.0, 694.0)], Some((0.25, 0.1))),
            ],
        ),
        'I' => (
            300.0,
            &[
                (&[(150.0, 700.0), (150.0, 350.0), (150.0, 0.0)], None),
                (&[(60.0, 700.0), (150.0, 712.0), (240.0, 700.0)], Some((0.4, 0.4))),
                (&[(60.0, 0.0), (150.0, -12.0), (240.0, 0.0)], Some((0.4, 0.4))),
            ],
        ),
        'L' => (
            560.0,
            &[
                (&[(130.0, 700.0), (130.0, 360.0), (130.0, 0.0)], None),
                (&[(130.0, 10.0), (330.0, 0.0), (500.0, 10.0), (560.0, 90.0)], Some((0.6, 0.3))),
                (&[(40.0, 700.0), (230.0, 700.0)], Some((0.3, 0.3))),
            ],
        ),
        'P' => (
            560.0,
            &[
                (&[(130.0, 700.0), (130.0, 350.0), (130.0, 0.0)], None),
                (&[(130.0, 690.0), (300.0, 712.0), (450.0, 660.0), (500.0, 530.0), (440.0, 400.0), (300.0, 345.0), (130.0, 352.0)], None),
                (&[(40.0, 700.0), (130.0, 704.0)], Some((0.3, 0.1))),
                (&[(40.0, 0.0), (130.0, -10.0), (230.0, 0.0)], Some((0.3, 0.3))),
            ],
        ),
        'C' => (
            620.0,
            &[(
                &[
                    (560.0, 590.0),
                    (450.0, 700.0),
                    (290.0, 700.0),
                    (130.0, 590.0),
                    (70.0, 360.0),
                    (130.0, 120.0),
                    (300.0, 0.0),
                    (470.0, 0.0),
                    (580.0, 110.0),
                ],
                None,
            )],
        ),
        'S' => (
            560.0,
            &[(
                &[
                    (500.0, 620.0),
                    (380.0, 710.0),
                    (210.0, 700.0),
                    (110.0, 600.0),
                    (150.0, 470.0),
                    (330.0, 380.0),
                    (470.0, 270.0),
                    (480.0, 120.0),
                    (370.0, 10.0),
                    (190.0, 0.0),
                    (60.0, 90.0),
                ],
                None,
            )],
        ),
        'a' => (
            500.0,
            &[
                (&[(110.0, 380.0), (200.0, 470.0), (330.0, 460.0), (400.0, 370.0), (400.0, 120.0), (420.0, 20.0), (470.0, 0.0)], None),
                (&[(400.0, 260.0), (230.0, 250.0), (110.0, 170.0), (120.0, 40.0), (230.0, -5.0), (330.0, 30.0), (400.0, 120.0)], None),
            ],
        ),
        'b' => (
            500.0,
            &[
                (&[(100.0, 760.0), (100.0, 380.0), (100.0, 0.0)], None),
                (&[(100.0, 330.0), (220.0, 465.0), (370.0, 450.0), (440.0, 260.0), (380.0, 60.0), (230.0, -5.0), (100.0, 50.0)], None),
            ],
        ),
        'c' => (
            440.0,
            &[(
                &[(380.0, 400.0), (290.0, 470.0), (170.0, 460.0), (85.0, 370.0), (70.0, 220.0), (120.0, 70.0), (240.0, -5.0), (390.0, 55.0)],
                None,
            )],
        ),
        'd' => (
            510.0,
            &[
                (&[(400.0, 360.0), (300.0, 465.0), (170.0, 450.0), (80.0, 290.0), (110.0, 90.0), (220.0, -5.0), (320.0, 30.0), (400.0, 130.0)], None),
                (&[(400.0, 760.0), (400.0, 380.0), (400.0, 120.0), (420.0, 20.0), (470.0, 0.0)], None),
            ],
        ),
        'e' => (
            470.0,
            &[(
                &[
                    (80.0, 250.0),
                    (250.0, 250.0),
                    (400.0, 260.0),
                    (370.0, 410.0),
                    (240.0, 475.0),
                    (110.0, 420.0),
                    (70.0, 240.0),
                    (130.0, 60.0),
                    (270.0, -5.0),
                    (420.0, 70.0),
                ],
                None,
            )],
        ),
        'g' => (
            500.0,
            &[
                (
                    &[(250.0, 470.0), (110.0, 410.0), (90.0, 280.0), (180.0, 180.0), (300.0, 190.0), (390.0, 300.0), (360.0, 430.0), (250.0, 470.0)],
                    None,
                ),
                (&[(390.0, 470.0), (400.0, 200.0), (400.0, -60.0), (330.0, -200.0), (180.0, -230.0), (70.0, -170.0)], None),
            ],
        ),
        'h' => (
            510.0,
            &[
                (&[(100.0, 760.0), (100.0, 380.0), (100.0, 0.0)], None),
                (&[(100.0, 360.0), (200.0, 470.0), (320.0, 460.0), (390.0, 380.0), (390.0, 120.0), (410.0, 20.0), (460.0, 0.0)], None),
            ],
        ),
        'i' => (
            220.0,
            &[(&[(100.0, 470.0), (100.0, 240.0), (100.0, 0.0)], None), (&[(95.0, 620.0), (110.0, 650.0)], Some((0.6, 0.6)))],
        ),
        'l' => (230.0, &[(&[(100.0, 760.0), (100.0, 380.0), (100.0, 40.0), (150.0, 0.0), (200.0, 10.0)], None)]),
        'm' => (
            790.0,
            &[
                (&[(100.0, 470.0), (100.0, 240.0), (100.0, 0.0)], None),
                (&[(100.0, 360.0), (200.0, 470.0), (320.0, 460.0), (380.0, 380.0), (380.0, 0.0)], None),
                (&[(380.0, 360.0), (480.0, 470.0), (600.0, 460.0), (660.0, 380.0), (660.0, 120.0), (680.0, 20.0), (730.0, 0.0)], None),
            ],
        ),
        'n' => (
            510.0,
            &[
                (&[(100.0, 470.0), (100.0, 240.0), (100.0, 0.0)], None),
                (&[(100.0, 360.0), (200.0, 470.0), (320.0, 460.0), (390.0, 380.0), (390.0, 120.0), (410.0, 20.0), (460.0, 0.0)], None),
            ],
        ),
        'o' => (
            500.0,
            &[(
                &[
                    (250.0, 470.0),
                    (110.0, 410.0),
                    (70.0, 230.0),
                    (120.0, 50.0),
                    (250.0, -5.0),
                    (390.0, 60.0),
                    (430.0, 240.0),
                    (380.0, 420.0),
                    (250.0, 470.0),
                ],
                None,
            )],
        ),
        'r' => (
            380.0,
            &[
                (&[(100.0, 470.0), (100.0, 240.0), (100.0, 0.0)], None),
                (&[(100.0, 340.0), (190.0, 460.0), (300.0, 470.0), (360.0, 420.0)], Some((1.0, 0.7))),
            ],
        ),
        's' => (
            420.0,
            &[(
                &[
                    (360.0, 420.0),
                    (260.0, 475.0),
                    (130.0, 450.0),
                    (90.0, 360.0),
                    (180.0, 270.0),
                    (320.0, 200.0),
                    (370.0, 100.0),
                    (300.0, 10.0),
                    (160.0, -5.0),
                    (50.0, 60.0),
                ],
                None,
            )],
        ),
        't' => (
            340.0,
            &[
                (&[(150.0, 640.0), (150.0, 300.0), (150.0, 80.0), (210.0, 0.0), (300.0, 10.0)], None),
                (&[(50.0, 460.0), (300.0, 470.0)], Some((0.6, 0.6))),
            ],
        ),
        'u' => (
            510.0,
            &[
                (&[(90.0, 470.0), (90.0, 140.0), (140.0, 20.0), (260.0, -5.0), (390.0, 80.0)], None),
                (&[(390.0, 470.0), (390.0, 120.0), (410.0, 20.0), (460.0, 0.0)], None),
            ],
        ),
        'y' => (
            480.0,
            &[
                (&[(40.0, 470.0), (150.0, 240.0), (250.0, 30.0)], Some((0.7, 1.0))),
                (&[(450.0, 470.0), (320.0, 150.0), (200.0, -120.0), (110.0, -220.0), (20.0, -200.0)], None),
            ],
        ),
        _ => return None,
    })
}

/// Between two letters.
const GAP: f32 = 30.0;

/// A word's pieces and its width (em/1000). Letters without a glyph are
/// left out.
fn word_polys(text: &str) -> (Vec<Vec<Pt>>, f32) {
    let mut x = 0.0;
    let mut polys = Vec::new();
    for ch in text.chars() {
        let Some((advance, strokes)) = glyph(ch) else { continue };
        for (pts, taper) in strokes {
            for poly in sweep(pts, *taper, PEN) {
                polys.push(poly.into_iter().map(|(px, py)| (px + x, py)).collect());
            }
        }
        x += advance + GAP;
    }
    (polys, (x - GAP).max(0.0))
}

/// Whether every letter of `text` can be written.
pub fn writes(text: &str) -> bool {
    text.chars().all(|c| glyph(c).is_some())
}

const DEPTH_WORD: &Stops = &[(0.0, 0x2a2633, 1.0), (0.45, 0x0b0a0e, 1.0), (1.0, 0x020203, 1.0)];
const IRID_WORD: &Stops =
    &[(0.0, 0x5b3cc4, 0.0), (0.35, 0x3f6fd8, 0.13), (0.5, 0x2fb3a6, 0.10), (0.65, 0xc0569e, 0.12), (1.0, 0x5b3cc4, 0.0)];

/// `text` in the calligraphic glass lettering, its letters `height` pixels
/// from the top of the ascenders to the lowest descender, with a margin
/// around them for the glow.
pub fn word(text: &str, height: f32) -> Canvas {
    let (polys, width) = word_polys(text);
    let bottom = if text.contains(['g', 'y']) { -240.0 } else { -60.0 };
    let seed = text.bytes().fold(0u64, |s, b| s.wrapping_mul(31).wrapping_add(u64::from(b)));
    glass(&polys, width, 780.0, bottom, height.max(4.0), 40.0, seed)
}

/// The sharpened underline: one flat pen stroke, hairline at both ends and
/// full in the middle with a slight rise, as a calligrapher's swash, in the
/// same glass; `height` pixels tall without its margin.
pub fn underline(height: f32) -> Canvas {
    // A nearly upright nib: a flat stroke at its widest is thick.
    let pen = Nib { angle: 80f32.to_radians(), ..PEN };
    let (length, mid) = (6000.0, 3000.0);
    let mut polys = sweep(&[(0.0, 0.0), (mid * 0.5, 14.0), (mid, 22.0)], Some((0.05, 1.0)), pen);
    polys.extend(sweep(&[(mid, 22.0), (mid * 1.5, 14.0), (length, 0.0)], Some((1.0, 0.05)), pen));
    glass(&polys, length, 80.0, -80.0, height.max(4.0), 30.0, 7)
}

/// Shapes (em/1000, y up, `width` wide, from `bottom` to `top`) in dark glass
/// `h` pixels tall, with `pad` em/1000 of margin: a cast shadow and a pale
/// aura so it reads on deep red, a bevelled rim lit from below, the depth,
/// facets and ridges of the glass, a rainbow sheen and the light's
/// reflections.
fn glass(polys: &[Vec<Pt>], width: f32, top: f32, bottom: f32, h: f32, pad: f32, seed: u64) -> Canvas {
    let scale = h / (top - bottom);
    let (w_px, h_px) = (((width + 2.0 * pad) * scale) as usize + 2, (h + 2.0 * pad * scale) as usize + 2);
    let (wf, hf) = (w_px as f32, h_px as f32);
    let to_px = |(x, y): Pt| ((pad + x) * scale, (pad + top - y) * scale);
    let shape: Vec<Vec<Pt>> = polys.iter().map(|p| p.iter().map(|&q| to_px(q)).collect()).collect();
    let mask = fill(&shape, w_px, h_px);
    let (_, bt, _, bb) = mask.bounds();
    let mut c = Canvas::new(w_px, h_px);
    c.paint(Some(&shift(&blur(&mask, h / 30.0), 0.0, h / 40.0)), None, 0.55, |_, _| [0.0, 0.0, 0.0, 1.0]);
    c.paint(Some(&blur(&mask, h / 18.0)), None, 0.22, |_, _| rgba(0xc9bfe0, 1.0));
    let rim: &Stops = &[(0.0, 0xd4cde6, 1.0), (0.35, 0x5a5468, 1.0), (1.0, 0x1a181f, 1.0)];
    c.paint(Some(&dilate(&mask, (h / 70.0).max(1.0))), None, 1.0, |_, y| ramp(rim, (bb - y) / (bb - bt)));
    c.paint(None, Some(&mask), 1.0, |x, y| {
        let (dx, dy) = (x / wf - 0.3, y / hf - 0.15);
        ramp(DEPTH_WORD, (dx * dx + dy * dy).sqrt() / 1.1)
    });
    let mut rng = Rng::new(seed);
    for _ in 0..(width / 120.0) as usize + 4 {
        let (x0, y0) = (rng.range(-pad, width), rng.range(bottom, top));
        let quad: Vec<Pt> = (0..4).map(|_| to_px((x0 + rng.range(-160.0, 160.0), y0 + rng.range(-200.0, 200.0)))).collect();
        let shade = [0x1c1a22, 0x060608, 0x141218, 0x0d0c10, 0x050507][rng.below(5)];
        c.paint(Some(&fill(&[quad], w_px, h_px)), Some(&mask), 0.9, |_, _| rgba(shade, 1.0));
    }
    let mut ridges = Vec::new();
    for _ in 0..(width / 200.0) as usize + 2 {
        let x0 = rng.range(0.0, width);
        let (x1, y1) = (x0 + rng.range(-120.0, 120.0), rng.range(bottom, top / 2.0));
        ridges.push(line(to_px((x0, top)), to_px((x1, y1)), (5.0 * scale).max(0.5)));
    }
    c.paint(None, Some(&mask), 1.0, |x, y| ramp(IRID_WORD, (x / wf + y / hf) / 2.0));
    glow_lines(&mut c, &fill(&ridges, w_px, h_px), &mask, (h / 45.0).max(0.6), 0.8);
    // The light's reflection along the bottom of every stroke, and a streak
    // across the letters.
    let soft = (h / 90.0).max(0.6);
    let lift = h / 22.0;
    let (lt, lb) = (bt - lift, bb - lift);
    let spec: &Stops = &[(0.0, 0xffffff, 0.85), (0.22, 0xffffff, 0.0), (1.0, 0xffffff, 0.0)];
    c.paint(Some(&blur(&shift(&mask, 0.0, -lift), soft)), Some(&mask), 1.0, |_, y| ramp(spec, (lb - y) / (lb - lt)));
    let band = (hf * 0.18, hf * 0.18 + (h / 50.0).max(1.0));
    let streak = fill(&[vec![(0.0, band.0), (wf, band.0), (wf, band.1), (0.0, band.1)]], w_px, h_px);
    c.paint(Some(&blur(&streak, soft)), Some(&mask), 0.28, |_, _| WHITE);
    c
}

// ---- The VIbe mark ----

/// The b and e of the mark against its capitals: well under half their
/// height, so the VI leads.
const BE: f32 = 0.5;

/// A ring (or an arc of one, from `start` to `end` radians) of outer radius
/// `ro` and inner `ri` around `c`, as one polygon: the outer edge one way,
/// the inner the other, so its middle stays open.
fn ring(c: Pt, ro: f32, ri: f32, start: f32, end: f32) -> Vec<Pt> {
    let n = 48;
    let at = |r: f32, k: usize| {
        let t = start + (end - start) * k as f32 / n as f32;
        (c.0 + r * t.cos(), c.1 + r * t.sin())
    };
    let mut out: Vec<Pt> = (0..=n).map(|k| at(ro, k)).collect();
    out.extend((0..=n).rev().map(|k| at(ri, k)));
    out
}

/// The mark's letters (em/1000, y up): a sharp V and a slab-serif I at full
/// height, then a round b and e at [`BE`] of it on the same baseline; and
/// its width.
fn brand_polys() -> (Vec<Vec<Pt>>, f32) {
    let mut polys = Vec::new();
    let t = 92.0;
    polys.push(vec![(0.0, 710.0), (t + 20.0, 710.0), (210.0, 120.0), (300.0, 710.0), (300.0 + t + 20.0, 710.0), (250.0, 0.0), (170.0, 0.0)]);
    let x = 440.0;
    polys.push(vec![
        (x, 710.0),
        (x + 260.0, 710.0),
        (x + 260.0, 630.0),
        (x + 130.0 + t / 2.0, 630.0),
        (x + 130.0 + t / 2.0, 80.0),
        (x + 260.0, 80.0),
        (x + 260.0, 0.0),
        (x, 0.0),
        (x, 80.0),
        (x + 130.0 - t / 2.0, 80.0),
        (x + 130.0 - t / 2.0, 630.0),
        (x, 630.0),
    ]);
    // The small letters' strokes thinner in proportion, so their counters
    // stay open.
    let (x, r, t) = (740.0, 190.0 * BE, 104.0 * BE);
    polys.push(vec![(x, 700.0 * BE), (x + t, 700.0 * BE), (x + t, 0.0), (x, 0.0)]);
    polys.push(ring((x + r, r), r, r - t, 0.0, std::f32::consts::TAU));
    let x = x + 2.0 * r + 36.0;
    polys.push(ring((x + r, r), r, r - t, 0.0, 318f32.to_radians()));
    polys.push(vec![(x + 18.0, r - t / 2.0 + 4.0), (x + 2.0 * r, r - t / 2.0 + 4.0), (x + 2.0 * r, r + t / 2.0 - 4.0), (x + 18.0, r + t / 2.0 - 4.0)]);
    (polys, x + 2.0 * r + 10.0)
}

/// The VIbe mark in obsidian, about `height` pixels tall with its margin: a
/// bevelled rim, faceted dark glass with a sheen, and fracture lines through
/// it glowing red. On nothing: the launcher's bar and the game's picture show
/// through around it.
pub fn brand(height: f32) -> Canvas {
    let (polys, width) = brand_polys();
    let (top, bottom, pad) = (780.0, -90.0, 70.0);
    // The letters' own height, so that with the margin it is `height`.
    let h = ((height - 2.0) / (1.0 + 2.0 * pad / (top - bottom))).max(4.0);
    let scale = h / (top - bottom);
    let (w_px, h_px) = (((width + 2.0 * pad) * scale) as usize + 2, (h + 2.0 * pad * scale) as usize + 2);
    let to_px = |(x, y): Pt| ((pad + x) * scale, (pad + top - y) * scale);
    let shape: Vec<Vec<Pt>> = polys.iter().map(|p| p.iter().map(|&q| to_px(q)).collect()).collect();
    let mask = fill(&shape, w_px, h_px);
    let (_, bt, _, bb) = mask.bounds();
    let up = |y: f32| (bb - y) / (bb - bt);
    let (wf, hf) = (w_px as f32, h_px as f32);
    let mut c = Canvas::new(w_px, h_px);
    c.paint(Some(&shift(&blur(&mask, h / 30.0), 0.0, h / 40.0)), None, 0.55, |_, _| [0.0, 0.0, 0.0, 1.0]);
    // A faint ember aura, so the dark glass reads on dark and red alike.
    c.paint(Some(&blur(&mask, h / 14.0)), None, 0.18, |_, _| rgba(0xff3030, 1.0));
    let rim: &Stops = &[(0.0, 0xcfc8e2, 1.0), (0.5, 0x4a4556, 1.0), (1.0, 0x16141a, 1.0)];
    c.paint(Some(&dilate(&mask, (h / 110.0).max(1.0))), None, 1.0, |_, y| ramp(rim, up(y)));
    let face: &Stops = &[(0.0, 0x1d1b22, 1.0), (0.55, 0x0a090c, 1.0), (1.0, 0x000000, 1.0)];
    c.paint(Some(&mask), None, 1.0, |_, y| ramp(face, up(y)));
    let mut rng = Rng::new(0x5642_6265);
    for _ in 0..12 {
        let (x0, y0) = (rng.range(0.0, width), rng.range(0.0, 710.0));
        let quad: Vec<Pt> = (0..4).map(|_| to_px((x0 + rng.range(-180.0, 180.0), y0 + rng.range(-220.0, 220.0)))).collect();
        let shade = [0x1c1a22, 0x060608, 0x141218, 0x0d0c10, 0x050507][rng.below(5)];
        c.paint(Some(&fill(&[quad], w_px, h_px)), Some(&mask), 0.85, |_, _| rgba(shade, 1.0));
    }
    c.paint(None, Some(&mask), 1.0, |x, y| ramp(IRID_WORD, (x / wf + y / hf) / 2.0));
    // The fracture lines: each runs from the top down through the letters,
    // turning once, with a short branch.
    let mut cracks = Vec::new();
    let thin = (10.0 * scale).max(1.0);
    for i in 0..7 {
        let x0 = width * (i as f32 + rng.range(0.1, 0.9)) / 7.0;
        let a = (x0, 760.0);
        let b = (x0 + rng.range(-140.0, 140.0), rng.range(280.0, 480.0));
        let d = (b.0 + rng.range(-160.0, 160.0), -40.0);
        cracks.push(line(to_px(a), to_px(b), thin));
        cracks.push(line(to_px(b), to_px(d), thin));
        let e = (b.0 + rng.range(-200.0, 200.0), b.1 + rng.range(-200.0, 120.0));
        cracks.push(line(to_px(b), to_px(e), thin * 0.7));
    }
    glow_lines(&mut c, &fill(&cracks, w_px, h_px), &mask, (h / 32.0).max(1.0), 1.0);
    let band = (hf * 0.25, hf * 0.25 + (h / 60.0).max(1.5));
    let streak = fill(&[vec![(0.0, band.0), (wf, band.0), (wf, band.1), (0.0, band.1)]], w_px, h_px);
    c.paint(Some(&blur(&streak, (h / 50.0).max(0.8))), Some(&mask), 0.1, |_, _| rgba(0xe8e2f4, 1.0));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(m: &Mask) -> f32 {
        m.a.iter().sum()
    }

    #[test]
    fn a_square_covers_its_area_and_its_edges_in_part() {
        let m = fill(&[vec![(2.0, 2.0), (6.5, 2.0), (6.5, 5.0), (2.0, 5.0)]], 10, 8);
        assert!((sum(&m) - 4.5 * 3.0).abs() < 0.01, "{}", sum(&m));
        assert!((m.a[3 * 10 + 6] - 0.5).abs() < 0.01);
        assert_eq!(m.a[3 * 10 + 7], 0.0);
    }

    #[test]
    fn overlapping_pieces_add_up_whichever_way_they_run() {
        let one = vec![(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
        let other: Vec<Pt> = vec![(3.0, 0.0), (9.0, 0.0), (9.0, 6.0), (3.0, 6.0)].into_iter().rev().collect();
        let m = fill(&[one, other], 10, 6);
        assert!((sum(&m) - 54.0).abs() < 0.01, "{}", sum(&m));
    }

    #[test]
    fn a_ring_keeps_its_middle_open() {
        let m = fill(&[ring((10.0, 10.0), 8.0, 4.0, 0.0, std::f32::consts::TAU)], 20, 20);
        assert_eq!(m.a[10 * 20 + 10], 0.0);
        assert!(m.a[10 * 20 + 16] > 0.99);
    }

    #[test]
    fn paths_read_lines_and_curves() {
        let p = path("M 0 0 L 10 0 C 10 5, 10 5, 10 10 L 0 10 Z M 20 20 L 30 20 L 30 30 Z");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].len(), 2 + 16 + 1);
        assert_eq!(p[0][17], (10.0, 10.0));
    }

    #[test]
    fn every_word_of_the_bar_can_be_written() {
        for w in ["Library", "Controls", "Builds", "Settings"] {
            assert!(writes(w), "{w}");
        }
    }

    #[test]
    fn blur_and_dilate_keep_or_grow_the_shape() {
        let m = fill(&[vec![(4.0, 4.0), (8.0, 4.0), (8.0, 8.0), (4.0, 8.0)]], 12, 12);
        assert!((sum(&blur(&m, 1.0)) - sum(&m)).abs() < 0.2);
        let d = dilate(&m, 1.0);
        assert!(sum(&d) > sum(&m) + 10.0 && d.a[6 * 12 + 3] > 0.9);
        let s = shift(&m, 2.0, 0.0);
        assert_eq!(s.a[6 * 12 + 9], 1.0);
    }

    #[test]
    fn the_logo_is_drawn_with_its_rim_and_dark_glass() {
        let c = logo(64);
        let px = c.rgba8();
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
        // Inside the thick stroke: dark and solid. A corner: empty.
        let inside = at(22, 32);
        assert_eq!(inside[3], 255);
        assert!(inside[0] < 90 && inside[1] < 90 && inside[2] < 110, "{inside:?}");
        assert_eq!(at(1, 62)[3], 0);
    }

    #[test]
    fn words_and_the_mark_have_their_size() {
        let w = word("Library", 30.0);
        assert!(w.h >= 30 && w.h < 40 && w.w > 2 * w.h, "{}x{}", w.w, w.h);
        assert!(w.px.iter().any(|p| p[3] > 0.99));
        let u = underline(8.0);
        assert!(u.w > 20 * u.h);
        let b = brand(120.0);
        assert!(b.h <= 122 && b.h >= 110 && b.w > b.h, "{}x{}", b.w, b.h);
        // Glowing red somewhere in the glass.
        assert!(b.rgba8().as_chunks::<4>().0.iter().any(|p| p[3] > 200 && p[0] > 200 && p[1] < 120));
    }

    /// The pictures as PNG files in `VIbe_ART_PREVIEW` (a folder), on the bar's
    /// deep red and on near black, to look at by eye.
    #[test]
    #[ignore = "by hand: VIbe_ART_PREVIEW=<folder>"]
    fn preview() {
        let Some(dir) = std::env::var_os("VIbe_ART_PREVIEW") else { return };
        let dir = std::path::PathBuf::from(dir);
        let save = |name: &str, c: &Canvas, ground: [f32; 3]| {
            let mut bg = Canvas::new(c.w + 40, c.h + 40);
            bg.paint(None, None, 1.0, |_, _| [ground[0], ground[1], ground[2], 1.0]);
            bg.draw(c, 20, 20);
            image::save_buffer(dir.join(name), &bg.rgba8(), bg.w as u32, bg.h as u32, image::ExtendedColorType::Rgba8).unwrap();
        };
        let red = [92.0 / 255.0, 10.0 / 255.0, 20.0 / 255.0];
        let dark = [0.05, 0.06, 0.08];
        save("brand-red.png", &brand(160.0), red);
        save("brand-dark.png", &brand(320.0), dark);
        save("logo.png", &logo(256), dark);
        save("logo-32.png", &logo(32), dark);
        save("tab.png", &word("Controls", 40.0), red);
        save("tab-builds.png", &word("Builds", 40.0), red);
    }
}
