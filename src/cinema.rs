//! Retained cinematic layers. Times are zero-based frame numbers, distances native pixels.
use crate::{err, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path, sync::Arc};
#[path = "mesh.rs"]
mod mesh;
pub use mesh::Mesh;
type Track = Vec<[f32; 3]>;
fn sample(keys: &Track, t: f32) -> [f32; 2] {
    let mut prev = *keys.first().unwrap_or(&[0.; 3]);
    for &[k, x, y] in keys {
        if t <= k {
            let a = ((t - prev[0]) / (k - prev[0]).max(0.001)).clamp(0., 1.);
            return [prev[1] + (x - prev[1]) * a, prev[2] + (y - prev[2]) * a];
        }
        prev = [k, x, y]
    }
    [prev[1], prev[2]]
}
#[derive(Clone, Deserialize, Serialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub z: f32,
    pub keys: Track,
    pub range: Option<[u32; 2]>,
    pub paint: Vec<Stroke>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<Mesh>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Stroke(
    pub String,
    pub String,
    pub Vec<i32>,
    #[serde(default)] pub usize,
);
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub kind: String,
    pub keys: Track,
    pub height: f32,
    pub radius: f32,
    pub rgb: [f32; 3],
    #[serde(default)]
    pub aim: [f32; 2],
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limb {
    pub root: Track,
    pub goal: Track,
    pub lengths: [f32; 2],
    pub bend: f32,
    pub radius: u32,
    pub cloth: String,
    pub hand: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    #[serde(default)]
    pub ribbon: bool,
    pub root: Track,
    pub length: f32,
    pub width: f32,
    pub color: String,
    pub drag: f32,
    #[serde(default)]
    pub collisions: Vec<[f32; 3]>,
}
#[derive(Clone, Deserialize, Serialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inserts: Vec<Insert>,
    pub version: u32,
    pub rev: u64,
    pub w: usize,
    pub h: usize,
    pub frames: u32,
    pub fps: u32,
    pub layers: Vec<Layer>,
    pub camera: Track,
    pub wind: Track,
    pub chains: Vec<Chain>,
    pub limbs: Vec<Limb>,
    pub lights: Vec<Light>,
    pub ambient: [f32; 3],
    pub fog: [f32; 3],
    pub rain: u32,
    pub water: usize,
    // normal x,y, roughness, specular, emission
    pub surfaces: Vec<[f32; 5]>,
    pub palette: Vec<String>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Insert {
    pub start: u32,
    pub name: String,
    pub shot: Shot,
}
fn hex(s: &str) -> Result<[u8; 4]> {
    if !matches!(s.len(), 6 | 8) || !s.is_ascii() {
        return err("expected RRGGBB or RRGGBBAA");
    }
    let mut c = [255; 4];
    for (i, b) in s.as_bytes().chunks(2).enumerate() {
        c[i] = u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).map_err(|_| "invalid hex")?
    }
    Ok(c)
}
impl Shot {
    pub fn load(path: &Path) -> Result<Self> {
        use std::io::Read;
        let mut data = vec![];
        fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(16_777_217)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() > 16_777_216 {
            return err("shot exceeds 16 MiB");
        }
        if data.starts_with(&[31, 139]) {
            let mut decoded = vec![];
            flate2::read::GzDecoder::new(&data[..])
                .take(16_777_217)
                .read_to_end(&mut decoded)
                .map_err(|e| e.to_string())?;
            if decoded.len() > 16_777_216 {
                return err("decompressed shot exceeds 16 MiB");
            }
            data = decoded;
        }
        let s: Self = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        s.validate()?;
        Ok(s)
    }
    fn color(&self, s: &str) -> Result<[u8; 4]> {
        if let Some(i) = s.strip_prefix('@') {
            hex(self
                .palette
                .get(i.parse::<usize>().map_err(|_| "palette index")?)
                .ok_or("palette index")?)
        } else {
            hex(s)
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 3
            || !(1..=4096).contains(&self.w)
            || !(1..=4096).contains(&self.h)
            || !(1..=14400).contains(&self.frames)
            || !(1..=120).contains(&self.fps)
            || self.layers.len() > 2048
            || self.lights.len() > 32
            || self.chains.len() > 256
            || self.rain > 50000
            || self.water > self.h
            || self.surfaces.len() > 255
        {
            return err("invalid v3 dimensions, timing or resources");
        }
        let limit = std::env::var("CELFORGE_MEMORY_MIB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(768)
            .clamp(16, 4096);
        if self.w * self.h * 32 > limit * 1024 * 1024 {
            return err("frame workspace exceeds CELFORGE_MEMORY_MIB");
        }
        let mut end = 0;
        for cut in &self.inserts {
            let part = &cut.shot;
            if !part.inserts.is_empty()
                || cut.name.is_empty()
                || cut.start < end
                || cut.start > self.frames
                || part.frames > self.frames - cut.start
                || part.fps != self.fps
            {
                return err("invalid, nested or overlapping insert");
            }
            part.validate()?;
            if self.w % part.w != 0 || self.h % part.h != 0 || self.w / part.w != self.h / part.h {
                return err("insert must scale by a uniform positive integer");
            }
            end = cut.start + part.frames;
        }
        let track = |v: &Track| {
            v.len() <= 14400
                && v.windows(2).all(|p| p[1][0] > p[0][0])
                && v.iter().flatten().all(|x| x.abs() <= 32768.)
        };
        if !track(&self.wind) || !track(&self.camera) {
            return err("bad camera or wind keys");
        }
        for c in &self.palette {
            hex(c)?;
        }
        for l in &self.lights {
            if !track(&l.keys)
                || !matches!(l.kind.as_str(), "point" | "sun" | "spot" | "area")
                || l.height <= 0.
                || l.radius <= 0.
                || l.rgb.iter().any(|v| !(0.0..=100.).contains(v))
            {
                return err("invalid light");
            }
        }
        if self.limbs.len() > 128 {
            return err("too many limbs");
        }
        for l in &self.limbs {
            self.color(&l.cloth)?;
            self.color(&l.hand)?;
            if !track(&l.root)
                || !track(&l.goal)
                || l.lengths.iter().any(|d| !(1.0..=1024.).contains(d))
                || !(1..=64).contains(&l.radius)
            {
                return err("invalid limb");
            }
        }
        for [x, y, r, s, e] in &self.surfaces {
            if x * x + y * y > 1.001
                || !(0.0..=1.).contains(r)
                || !(0.0..=4.).contains(s)
                || !(0.0..=100.).contains(e)
            {
                return err("invalid material");
            }
        }
        for c in &self.chains {
            self.color(&c.color)?;
            if !track(&c.root)
                || !(1.0..=1024.).contains(&c.length)
                || !(1.0..=128.).contains(&c.width)
                || !(0.0..=1.).contains(&c.drag)
                || c.collisions.len() > 32
                || c.collisions.iter().any(|[x, y, r]| {
                    x.abs() > 8192. || y.abs() > 8192. || !(0.0..=4096.).contains(r)
                })
            {
                return err("invalid chain");
            }
        }
        // Count simultaneous drawings, including both endpoints of an exposure.
        let mut cost = vec![0i64; self.frames as usize + 1];
        let mut names = std::collections::HashSet::new();
        for l in &self.layers {
            if !names.insert(&l.name)
                || l.name.is_empty()
                || !track(&l.keys)
                || !(0.0..=1.).contains(&l.z)
                || l.range.is_some_and(|[a, b]| a > b || b >= self.frames)
            {
                return err("bad layer, duplicate name or invalid keys");
            }
            let mut budget = 0u64;
            if let Some(mesh) = &l.mesh {
                if !l.keys.is_empty() || l.range.is_some() {
                    return err("mesh owns its full animation track");
                }
                budget += mesh.validate(self.frames)?;
            }
            let paint_cost = |ops: &[Stroke]| -> Result<u64> {
                let mut budget = 0;
                for Stroke(k, c, p, m) in ops {
                    self.color(c)?;
                    if *m > self.surfaces.len()
                        || p.iter().any(|v| v.unsigned_abs() > 8192)
                        || !match k.as_str() {
                            "rect" | "oval" => p.len() == 4 && p[2] > 0 && p[3] > 0,
                            "line" => p.len() == 4,
                            "poly" => p.len() >= 6 && p.len() <= 512 && p.len() % 2 == 0,
                            _ => false,
                        }
                    {
                        return Err(format!("bad stroke in {}", l.name));
                    }
                    budget += match k.as_str() {
                        "rect" | "oval" => (p[2] * p[3]) as u64,
                        "line" => 8192,
                        _ => p.len() as u64 * 16384,
                    };
                }
                Ok(budget)
            };
            budget += paint_cost(&l.paint)?;
            if let Some(mesh) = &l.mesh {
                budget += paint_cost(&mesh.eyelids)?;
                let mut peak = 0;
                for marks in &mesh.accents {
                    peak = peak.max(paint_cost(marks)?);
                }
                budget += peak;
            }
            let [start, end] = l.range.unwrap_or([0, self.frames - 1]);
            cost[start as usize] += budget as i64;
            cost[end as usize + 1] -= budget as i64;
        }
        let mut active = 0;
        for delta in cost {
            active += delta;
            if active > 1_500_000_000 {
                return err("paint budget exceeded");
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Default)]
struct Pixel {
    c: [u8; 4],
    z: f32,
    m: u8,
}
type Tile = [Pixel; 1024];
#[derive(Clone)]
struct Canvas {
    w: i32,
    h: i32,
    tiles: HashMap<(i32, i32), Arc<Tile>>,
}
impl Canvas {
    fn span(&mut self, mut x: i32, end: i32, y: i32, p: Pixel) {
        if y < 0 || y >= self.h {
            return;
        }
        x = x.max(0);
        let end = end.min(self.w);
        while x < end {
            let n = end.min((x / 32 + 1) * 32);
            let a = Arc::make_mut(
                self.tiles
                    .entry((x / 32, y / 32))
                    .or_insert_with(|| Arc::new([Pixel::default(); 1024])),
            );
            let i = (y % 32 * 32 + x % 32) as usize;
            let slice = &mut a[i..i + (n - x) as usize];
            if p.c[3] == 255 {
                slice.fill(p)
            } else if p.c[3] > 0 {
                for q in slice {
                    let alpha = p.c[3] as u32;
                    let b = q.c[3] as u32 * (255 - alpha);
                    let d = alpha * 255 + b;
                    for j in 0..3 {
                        q.c[j] =
                            ((p.c[j] as u32 * alpha * 255 + q.c[j] as u32 * b + d / 2) / d) as u8
                    }
                    q.c[3] = ((d + 127) / 255) as u8;
                    if alpha > 127 {
                        q.z = p.z;
                        q.m = p.m
                    }
                }
            }
            x = n
        }
    }
    fn draw(&mut self, k: &str, a: &[i32], dx: i32, dy: i32, p: Pixel) {
        let (x, y, w, h) = (a[0] + dx, a[1] + dy, a[2], a[3]);
        match k {
            "rect" => {
                for j in y.max(0)..(y + h).min(self.h) {
                    self.span(x, x + w, j, p)
                }
            }
            "oval" => {
                for j in 0..h {
                    let r = (1. - ((2 * j + 1 - h) as f32 / h as f32).powi(2)).sqrt();
                    let skip = ((1. - r) * w as f32 * 0.5).round() as i32;
                    self.span(x + skip, x + w - skip, y + j, p)
                }
            }
            "line" => {
                let n = (w - a[0]).abs().max((h - a[1]).abs()).max(1);
                for j in 0..=n {
                    let u = x + (w - a[0]) * j / n;
                    self.span(u, u + 1, y + (h - a[1]) * j / n, p)
                }
            }
            _ => {
                let mut edges = Vec::new();
                let ys = a.iter().skip(1).step_by(2);
                for j in
                    (*ys.clone().min().unwrap()).max(-dy)..(*ys.max().unwrap()).min(self.h - dy)
                {
                    edges.clear();
                    let mut i = a.len() - 2;
                    for b in (0..a.len()).step_by(2) {
                        if (a[i + 1] > j) != (a[b + 1] > j) {
                            edges.push(
                                (a[i] as f32
                                    + (j as f32 + 0.5 - a[i + 1] as f32) * (a[b] - a[i]) as f32
                                        / (a[b + 1] - a[i + 1]) as f32)
                                    .round() as i32
                                    + dx,
                            )
                        }
                        i = b
                    }
                    edges.sort_unstable();
                    for pair in edges.chunks_exact(2) {
                        self.span(pair[0], pair[1], j + dy, p)
                    }
                }
            }
        }
    }
    fn flat(&self) -> Vec<Pixel> {
        let mut a = vec![Pixel::default(); (self.w * self.h) as usize];
        for (&(x, y), tile) in &self.tiles {
            for j in 0..32 {
                let (i, k) = (x * 32, y * 32 + j);
                if k >= self.h {
                    break;
                }
                let start = (k * self.w + i) as usize;
                let n = 32.min(self.w - i) as usize;
                a[start..start + n].copy_from_slice(&tile[j as usize * 32..j as usize * 32 + n])
            }
        }
        a
    }
}
pub fn ik(a: [f32; 2], b: [f32; 2], upper: f32, lower: f32, bend: f32) -> [f32; 2] {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let d = x.hypot(y).max(0.001);
    let u = ((d * d + upper * upper - lower * lower) / (2. * d)).clamp(-upper, upper);
    let v = (upper * upper - u * u).max(0.).sqrt() * bend.signum();
    [a[0] + (x * u - y * v) / d, a[1] + (y * u + x * v) / d]
}
type Nodes = [[f32; 2]; 9];
#[derive(Default)]
struct Simulation {
    step: u32,
    state: Vec<(Nodes, Nodes)>,
}
fn solve(c: &Chain, s: &Shot, f: u32, cache: &mut Simulation, index: usize) -> Nodes {
    let mut pos = [sample(&c.root, 0.); 9];
    let step = c.length / 8.;
    for (i, p) in pos.iter_mut().enumerate() {
        p[1] += step * i as f32
    }
    let mut old = pos;
    if index < cache.state.len() {
        (pos, old) = cache.state[index];
    }
    for k in cache.step + 1..=f * 120 / s.fps {
        let t = k as f32 * s.fps as f32 / 120.;
        let wind = sample(&s.wind, t);
        pos[0] = sample(&c.root, t);
        for i in 1..9 {
            for j in 0..2 {
                let v = pos[i][j];
                pos[i][j] +=
                    (v - old[i][j]) * c.drag + (wind[j] + if j == 1 { 580. } else { 0. }) / 14400.;
                old[i][j] = v
            }
        }
        for _ in 0..6 {
            for i in 1..9 {
                let x = pos[i][0] - pos[i - 1][0];
                let y = pos[i][1] - pos[i - 1][1];
                let d = x.hypot(y).max(0.0001);
                for (j, v) in [x, y].into_iter().enumerate() {
                    let diff = v * (1. - step / d);
                    if i > 1 {
                        pos[i - 1][j] += diff * 0.5;
                        pos[i][j] -= diff * 0.5
                    } else {
                        pos[i][j] -= diff
                    }
                }
                for &[x, y, r] in &c.collisions {
                    let u = pos[i][0] - x;
                    let v = pos[i][1] - y;
                    let d = u.hypot(v);
                    if d < r && d > 0. {
                        pos[i] = [x + u * r / d, y + v * r / d]
                    }
                }
            }
        }
    }
    if index == cache.state.len() {
        cache.state.push((pos, old))
    } else {
        cache.state[index] = (pos, old)
    }
    pos
}
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x.wrapping_mul(0x846ca68b)
}
impl Shot {
    pub fn warnings(&self) -> Vec<String> {
        let mut issues = vec![];
        for (i, l) in self.limbs.iter().enumerate() {
            let [a, b] = l.lengths;
            for &[f, _, _] in l.root.iter().chain(&l.goal) {
                let [x, y] = sample(&l.root, f);
                let [u, v] = sample(&l.goal, f);
                let d = (x - u).hypot(y - v);
                if d > a + b + 0.5 || d < (a - b).abs() - 0.5 {
                    issues.push(format!("limb {i} unreachable at frame {f}"));
                    break;
                }
            }
        }
        for l in &self.layers {
            if l.paint.is_empty() {
                issues.push(format!("empty layer {}", l.name))
            }
        }
        if self.lights.is_empty() {
            issues.push("no dynamic lights".into())
        }
        issues.truncate(32);
        issues
    }
    pub fn render(&self, f: u32, pass: &str) -> Result<Vec<u8>> {
        self.validate()?;
        self.render_next(f, pass, &mut Simulation::default())
    }
    fn render_next(&self, f: u32, pass: &str, cache: &mut Simulation) -> Result<Vec<u8>> {
        if f >= self.frames
            || !matches!(
                pass,
                "beauty" | "depth" | "normal" | "albedo" | "light" | "physics" | "mesh"
            )
        {
            return err("unknown pass or frame");
        }
        if let Some(cut) = self
            .inserts
            .iter()
            .find(|c| f >= c.start && f - c.start < c.shot.frames)
        {
            let part = &cut.shot;
            let source = part.render_next(f - cut.start, pass, &mut Simulation::default())?;
            let scale = self.w / part.w;
            if scale == 1 {
                return Ok(source);
            }
            let mut out = vec![0; 4 * self.w * self.h];
            for (y, row) in out.chunks_exact_mut(4 * self.w).enumerate() {
                for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
                    let index = 4 * ((y / scale) * part.w + x / scale);
                    pixel.copy_from_slice(&source[index..index + 4]);
                }
            }
            return Ok(out);
        }
        let mut canvas = Canvas {
            tiles: HashMap::new(),
            w: self.w as i32,
            h: self.h as i32,
        };
        let t = f as f32;
        let [cx, cy] = sample(&self.camera, t);
        for l in &self.layers {
            if l.range.is_some_and(|[a, b]| f < a || f > b) {
                continue;
            }
            if let Some(mesh) = &l.mesh {
                mesh.draw(self, l, f, [cx, cy], &mut canvas, pass == "mesh")?;
                continue;
            }
            let [x, y] = sample(&l.keys, t);
            for Stroke(k, c, a, m) in &l.paint {
                canvas.draw(
                    k,
                    a,
                    (x - cx * l.z).round() as i32,
                    (y - cy * l.z).round() as i32,
                    Pixel {
                        c: self.color(c)?,
                        z: l.z,
                        m: *m as u8,
                    },
                )
            }
        }
        for l in &self.limbs {
            let root = sample(&l.root, t);
            let goal = sample(&l.goal, t);
            let [u, v] = l.lengths;
            let joint = ik(root, goal, u, v, l.bend);
            let mut color = self.color(&l.cloth)?;
            let r = l.radius as i32;
            for (a, b) in [(root, joint), (joint, goal)] {
                let n = ((a[0] - b[0]).hypot(a[1] - b[1]).ceil() as i32).max(1);
                for k in 0..=n {
                    let f = k as f32 / n as f32;
                    let x = (a[0] + (b[0] - a[0]) * f - cx).round() as i32;
                    let y = (a[1] + (b[1] - a[1]) * f - cy).round() as i32;
                    canvas.draw(
                        "oval",
                        &[x - r, y - r, 2 * r, 2 * r],
                        0,
                        0,
                        Pixel {
                            c: color,
                            z: 1.,
                            m: 0,
                        },
                    );
                }
                for ch in &mut color[..3] {
                    *ch = ch.saturating_add(17)
                }
            }
            let x = (goal[0] - cx).round() as i32;
            let y = (goal[1] - cy).round() as i32;
            let mut skin = self.color(&l.hand)?;
            canvas.draw(
                "oval",
                &[x - r, y - r, 2 * r, 2 * r],
                0,
                0,
                Pixel {
                    c: skin,
                    z: 1.,
                    m: 0,
                },
            );
            for ch in &mut skin[..3] {
                *ch = ch.saturating_sub(42)
            }
            for i in [-2, 1, 4] {
                canvas.span(
                    x,
                    x + r,
                    y + i,
                    Pixel {
                        c: skin,
                        z: 1.,
                        m: 0,
                    },
                )
            }
        }
        for (i, c) in self.chains.iter().enumerate() {
            let nodes = solve(c, self, f, cache, i);
            let color = self.color(&c.color)?;
            for (i, p) in nodes.windows(2).enumerate() {
                let w = (c.width * if c.ribbon { 1. } else { 1. - i as f32 / 9. }).ceil() as i32;
                let [x, y] = p[0];
                let [u, v] = p[1];
                for b in 0..w {
                    let mut col = color;
                    if b == 0 || (c.ribbon && b == w / 2) {
                        for q in &mut col[..3] {
                            *q = q.saturating_add(32)
                        }
                    }
                    if pass == "physics" {
                        col = [255, 100, 195, 255]
                    }
                    canvas.draw(
                        "line",
                        &[
                            x.round() as i32,
                            y.round() as i32,
                            u.round() as i32,
                            v.round() as i32,
                        ],
                        b - w / 2 - cx.round() as i32,
                        -cy.round() as i32,
                        Pixel {
                            c: col,
                            z: 1.,
                            m: 0,
                        },
                    )
                }
            }
        }
        cache.step = f * 120 / self.fps;
        let map = canvas.flat();
        drop(canvas);
        let mut out = vec![0; self.w * self.h * 4];
        let sources: Vec<_> = self
            .lights
            .iter()
            .map(|l| {
                let [x, y] = sample(&l.keys, t);
                (l, x - cx, y - cy)
            })
            .collect();
        let mut decode = [0.; 256];
        for (i, d) in decode.iter_mut().enumerate() {
            *d = (i as f32 / 255.).powf(2.2)
        }
        let mut encode = [0u8; 4096];
        for (i, d) in encode.iter_mut().enumerate() {
            *d = ((i as f32 / 4095.).powf(1. / 2.2) * 255.).round() as u8
        }
        for (i, p) in map.iter().enumerate() {
            if p.c[3] == 0 {
                continue;
            }
            let o = &mut out[i * 4..i * 4 + 4];
            o[3] = p.c[3];
            let x = (i % self.w) as f32;
            let y = (i / self.w) as f32;
            let [nx, ny, rough, spec, em] = if p.m == 0 {
                [0., 0., 1., 0., 0.]
            } else {
                self.surfaces[p.m as usize - 1]
            };
            let nz = (1. - nx * nx - ny * ny).max(0.).sqrt();
            match pass {
                "depth" => {
                    o[..3].fill((p.z * 255.) as u8);
                    continue;
                }
                "normal" => {
                    o[..3].copy_from_slice(&[
                        ((nx + 1.) * 127.) as u8,
                        ((ny + 1.) * 127.) as u8,
                        (nz * 255.) as u8,
                    ]);
                    continue;
                }
                "albedo" | "mesh" => {
                    o.copy_from_slice(&p.c);
                    continue;
                }
                _ => {}
            }
            let mut irradiance = self.ambient;
            let mut highlight = [0.; 3];
            let ao = if i >= self.w && map[i - self.w].z > p.z + 0.02 {
                0.65
            } else {
                1.
            };
            for (l, sx, sy) in &sources {
                let sun = l.kind == "sun";
                let (dx, dy) = if sun { (*sx, *sy) } else { (sx - x, sy - y) };
                let r2 = dx * dx + dy * dy;
                if !sun && r2 >= l.radius * l.radius {
                    continue;
                }
                let dist = (r2 + l.height * l.height).sqrt();
                let mut strength = if sun {
                    1.
                } else {
                    (1. - r2 / (l.radius * l.radius)).powi(2)
                        / (1. + 5. * r2 / (l.radius * l.radius))
                };
                if l.kind == "spot" {
                    strength *= (((-dx * l.aim[0] - dy * l.aim[1])
                        / (r2.sqrt() * l.aim[0].hypot(l.aim[1])).max(0.01)
                        - 0.65)
                        / 0.35)
                        .clamp(0., 1.)
                }
                let ndl = ((nx * dx + ny * dy + nz * l.height) / dist).max(0.);
                if ndl <= 0. {
                    continue;
                }
                for k in [2., 5., 10., 18., 30.] {
                    if k > dist {
                        break;
                    }
                    let xx = (x + dx * k / dist) as usize;
                    let yy = (y + dy * k / dist) as usize;
                    if xx < self.w
                        && yy < self.h
                        && map[yy * self.w + xx].z > p.z + 0.025 + k * l.height / dist / 220.
                    {
                        strength *= if l.kind == "area" { 0.7 } else { 0.33 };
                        break;
                    }
                }
                let shine = if spec > 0. {
                    spec * ((ndl + nz) / (2. + 2. * l.height / dist).sqrt())
                        .clamp(0., 1.)
                        .powf(2. + 70. * (1. - rough))
                } else {
                    0.
                };
                for j in 0..3 {
                    irradiance[j] += l.rgb[j] * strength * ndl;
                    highlight[j] += l.rgb[j] * strength * shine
                }
            }
            for j in 0..3 {
                let base = if pass == "light" {
                    0.34
                } else {
                    decode[p.c[j] as usize]
                };
                let v = base * (irradiance[j] * ao + em)
                    + highlight[j]
                    + self.fog[j] * (1. - p.z).powi(2);
                o[j] = encode[((v * 4095.) as usize).min(4095)]
            }
        }
        if pass == "beauty" {
            let (w, h) = (self.w, self.h);
            if self.water > 0 {
                for y in self.water..h {
                    let d = y - self.water;
                    if d >= self.water {
                        break;
                    }
                    let n = hash(y as u32 + f * 8 / self.fps);
                    let shift = (n % 9) as i32 - 4;
                    for x in 0..w {
                        let src = ((self.water - 1 - d) * w
                            + (x as i32 + shift).clamp(0, w as i32 - 1) as usize)
                            * 4;
                        let a = (y * w + x) * 4;
                        if map[a / 4].z > 0.71 {
                            continue;
                        }
                        let weight = if n % 4 == 0 { 2 } else { 1 };
                        for j in 0..3 {
                            out[a + j] = ((out[a + j] as u16 * (5 - weight)
                                + out[src + j] as u16 * weight)
                                / 5) as u8
                        }
                    }
                }
            }
            for k in 0..self.rain {
                let n = hash(k);
                let speed = 9 + k % 13;
                let x = (n % w as u32 + w as u32 - (f * 24 * (1 + k % 3) / self.fps) % w as u32)
                    % w as u32;
                let y = (hash(n) % h as u32 + f * 24 * speed / self.fps) % h as u32;
                for b in 0..speed / 3 {
                    let i = ((y + b) % h as u32) as usize * w + (x + b / 4) as usize % w;
                    for j in 0..3 {
                        out[4 * i + j] = out[4 * i + j].saturating_add((speed * 2) as u8)
                    }
                }
            }
        }
        Ok(out)
    }
    pub fn export(&self, path: &Path, frames: bool) -> Result<()> {
        self.validate()?;
        if frames && path.with_extension("frames").exists() {
            return err("frame directory exists");
        }
        let mut cache = Simulation::default();
        let file = fs::File::create_new(path).map_err(|e| e.to_string())?;
        let mut enc =
            png::Encoder::new(std::io::BufWriter::new(file), self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(self.frames, 1)
            .map_err(|e| e.to_string())?;
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer
            .set_frame_delay(1, self.fps as u16)
            .map_err(|e| e.to_string())?;
        let dir = path.with_extension("frames");
        if frames {
            fs::create_dir(&dir).map_err(|e| e.to_string())?
        }
        for f in 0..self.frames {
            let data = self.render_next(f, "beauty", &mut cache)?;
            if frames {
                fs::write(
                    dir.join(format!("{f:05}.png")),
                    crate::output::png(self.w, self.h, &data)?,
                )
                .map_err(|e| e.to_string())?
            }
            writer.write_image_data(&data).map_err(|e| e.to_string())?
        }
        writer.finish().map_err(|e| e.to_string())
    }
}
impl Shot {
    pub fn save(&self, path: &Path, expected: Option<u64>) -> Result<()> {
        use std::io::Write;
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if bytes.len() > 16_777_216 {
            return err("shot exceeds 16 MiB");
        }
        let bytes = if path.extension().is_some_and(|x| x == "cinez") {
            let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
            z.write_all(&bytes).map_err(|e| e.to_string())?;
            let data = z.finish().map_err(|e| e.to_string())?;
            if data.len() > 16_777_216 {
                return err("compressed shot too large");
            }
            data
        } else {
            bytes
        };
        let sibling = |suffix: &str| {
            let mut p = path.as_os_str().to_os_string();
            p.push(suffix);
            std::path::PathBuf::from(p)
        };
        let lock = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(sibling(".lockfile"))
            .map_err(|e| e.to_string())?;
        fs2::FileExt::lock_exclusive(&lock).map_err(|e| e.to_string())?;
        if path.exists() && Some(Self::load(path)?.rev) != expected {
            return err("stale shot on disk");
        }
        let tmp = sibling(".writing");
        let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
        let result = file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result.map_err(|e| e.to_string())
    }
}
#[derive(Default)]
pub struct Session {
    pub shot: Option<Shot>,
    past: Vec<Shot>,
    future: Vec<Shot>,
    disk: Option<(std::path::PathBuf, u64)>,
}
// Bake an eased move to ordinary keys so existing project readers can play it.
fn pan_keys(value: &serde_json::Value, frames: u32) -> Result<Track> {
    let [(first, x, y), (last, end_x, end_y)]: [(u32, f64, f64); 2] =
        serde_json::from_value(value.clone()).map_err(|_| "expected pan [[frame,x,y],[frame,x,y]]")?;
    if first >= last || last >= frames || frames > 14400 {
        return err("pan needs increasing frames within the shot");
    }
    Ok((first..=last).map(|frame| {
        let t = (frame - first) as f64 / (last - first) as f64;
        let ease = t * t * (3.0 - 2.0 * t);
        [frame as f32, (x + (end_x - x) * ease) as f32, (y + (end_y - y) * ease) as f32]
    }).collect())
}

impl Session {
    pub fn edit(&mut self, q: &serde_json::Value) -> Result<u64> {
        if let Some(path) = q["open"].as_str() {
            let s = Shot::load(Path::new(path))?;
            let rev = s.rev;
            *self = Self {
                shot: Some(s),
                disk: Some((path.into(), rev)),
                ..Default::default()
            };
            return Ok(rev);
        }
        if let Some(v) = q.get("create") {
            let mut s: Shot = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
            s.rev = 0;
            s.validate()?;
            *self = Self {
                shot: Some(s),
                ..Default::default()
            };
            return Ok(0);
        }
        let s = self.shot.as_ref().ok_or("open a shot")?;
        if let Some(file) = q["save"].as_str() {
            let p = Path::new(file);
            s.save(
                p,
                self.disk.as_ref().filter(|(d, _)| d == p).map(|(_, r)| *r),
            )?;
            self.disk = Some((p.into(), s.rev));
            return Ok(s.rev);
        }
        if q["base"] != s.rev {
            return err("stale shot revision");
        }
        let rev = s.rev.checked_add(1).ok_or("revision overflow")?;
        let mut next = match q["history"].as_str() {
            Some("undo") => {
                let old = self.past.pop().ok_or("nothing to undo")?;
                self.future.push(s.clone());
                old
            }
            Some("redo") => {
                let old = self.future.pop().ok_or("nothing to redo")?;
                self.past.push(s.clone());
                old
            }
            Some(_) => return err("unknown history action"),
            None => {
                let mut wire = serde_json::to_value(s).map_err(|e| e.to_string())?;
                for (k, v) in q["patch"].as_object().ok_or("expected patch")? {
                    if k == "pan" {
                        if q["patch"].as_object().unwrap().len() != 1 {
                            return err("apply pan as a separate patch");
                        }
                        wire["camera"] = serde_json::json!(pan_keys(v, s.frames)?);
                    } else if k=="gait" {
                        if q["patch"].as_object().unwrap().len()!=1{return err("bind the rest mesh in a separate edit")}
                        let mut shot=s.clone();
                        crate::motion::track(&mut shot,v)?;
                        wire=serde_json::to_value(shot).map_err(|e|e.to_string())?;
                    }else if k == "layer" {
                        let name = v["name"].as_str().ok_or("layer name")?;
                        let layers = wire["layers"].as_array_mut().unwrap();
                        if let Some(item) = layers.iter_mut().find(|l| l["name"] == name) {
                            *item = v.clone()
                        } else {
                            layers.push(v.clone())
                        }
                    } else {
                        wire[k] = v.clone()
                    }
                }
                let next: Shot = serde_json::from_value(wire).map_err(|e| e.to_string())?;
                next.validate()?;
                self.future.clear();
                self.past.push(s.clone());
                if self.past.len() > 8 {
                    self.past.remove(0);
                }
                next
            }
        };
        next.rev = rev;
        self.shot = Some(next);
        Ok(rev)
    }
}
