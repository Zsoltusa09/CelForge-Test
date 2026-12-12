//! Optional project-local production data. All generated marks are ordinary cels.
use super::*;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Studio {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub biped: Option<motion::Rig>,
    pub clips: Map<String, Vec<Value>>,
    pub notes: Map<String, String>,
    pub anchors: Map<String, Map<String, [i32; 2]>>,
    pub wind: i32,
    pub gusts: Vec<[i32; 3]>,
    pub obstacles: Vec<[i32; 4]>,
    pub contacts: Map<String, [i32; 2]>,
    pub bones: Map<String, (String, i32)>,
}
impl Studio {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    fn air(&self, t: f64) -> f64 {
        let mut v = self.wind as f64;
        for &[start, end, force] in &self.gusts {
            let u = (1000. * t - start as f64) / (end as f64 - start as f64);
            if (0.0..1.0).contains(&u) {
                v += force as f64 * (u * std::f64::consts::PI).sin()
            }
        }
        v.clamp(-8192., 8192.)
    }
}
#[derive(Debug)]
pub enum Command {
    Biped(Value),
    Clip(String, Vec<Value>),
    Use(String),
    At(String, String),
    Note(String, String),
    Anchor(String, [i32; 2]),
    Contact(String, [i32; 2]),
    Bone(String, String, i32),
    Wind(i32),
    Gust([i32; 3]),
    Obstacle([i32; 4]),
    Brush(String, Vec<i32>, u8),
    Scatter(String, [i32; 6]),
    Glow(String, i32, u8, u8),
    Follow(String),
    Preset(String, String, [i32; 4]),
    Reset(String),
    Chain(String, [i32; 4], u8),
    Limb(String, String, i32, u8),
    Particles(String, [i32; 6], u8),
    Timeline(usize, u32),
    Variant(String, String, bool),
}
use Command::*;
fn positive(v: &Value, max: i32) -> Result<i32> {
    number(v).and_then(|i| {
        if (1..=max).contains(&i) {
            Ok(i)
        } else {
            err("positive value outside tool limits")
        }
    })
}
impl Command {
    pub(super) fn parse(s: &State, k: &str, a: &[Value]) -> Result<Option<Self>> {
        let n = number;
        let id = ident;
        let c = |v: &Value| s.color(v);
        let op = match (k, a) {
            ("biped", [action, opts]) if opts.is_object() => Biped(json!([id(action)?, opts])),
            ("joint", [name, x, y]) => Biped(json!([id(name)?, n(x)?, n(y)?])),
            ("bake_motion", []) => Biped(Value::Null),
            ("clip", [k, ops]) => {
                let list = ops
                    .as_array()
                    .filter(|v| !v.is_empty() && v.len() <= 128)
                    .ok_or("clip expects 1..128 ops")?;
                if ops.to_string().len() > 32768 {
                    return err("clip too large");
                }
                for v in list {
                    if matches!(v[0].as_str(), Some("clip" | "use" | "bake" | "at")) {
                        return err("nested or retargeted clips are not supported");
                    }
                    Op::parse(s, v)?;
                }
                Clip(id(k)?, list.clone())
            }
            ("use" | "bake", [k]) => Use(id(k)?),
            ("at", [f, l]) => At(id(f)?, id(l)?),
            ("note", [key, text]) => Note(
                id(key)?,
                text.as_str()
                    .filter(|x| x.len() <= 512)
                    .ok_or("note needs <=512 bytes")?
                    .to_owned(),
            ),
            ("anchor" | "pose", [name, x, y]) => Anchor(id(name)?, [n(x)?, n(y)?]),
            ("contact", [name, y, speed]) => Contact(id(name)?, [n(y)?, n(speed)?]),
            ("bone", [name, b, len]) => Bone(id(name)?, id(b)?, positive(len, 1024)?),
            ("wind", [v]) => Wind(n(v)?),
            ("gust", [t, end, v]) if n(t)? >= 0 && n(end)? > n(t)? => Gust([n(t)?, n(end)?, n(v)?]),
            ("obstacle", [x, y, w, h]) => {
                Obstacle([n(x)?, n(y)?, positive(w, 512)?, positive(h, 512)?])
            }
            ("timeline", [count, fps]) => {
                Timeline(positive(count, 128)? as usize, positive(fps, 120)? as u32)
            }
            ("variant", [dest, src, axis]) if axis == "x" || axis == "y" => {
                Variant(id(dest)?, id(src)?, axis == "x")
            }
            ("scatter", [stamp, x, y, w, h, count, seed]) => Scatter(
                id(stamp)?,
                [
                    n(x)?,
                    n(y)?,
                    positive(w, 512)?,
                    positive(h, 512)?,
                    positive(count, 4096)?,
                    n(seed)?,
                ],
            ),
            ("curve", [x, y, mx, my, u, v, col]) => Brush(
                k.into(),
                vec![n(x)?, n(y)?, n(mx)?, n(my)?, n(u)?, n(v)?],
                c(col)?,
            ),
            ("taper", [x, y, u, v, r, col]) => Brush(
                k.into(),
                vec![n(x)?, n(y)?, n(u)?, n(v)?, positive(r, 32)?],
                c(col)?,
            ),
            ("cluster", [x, y, r, seed, col]) => Brush(
                k.into(),
                vec![n(x)?, n(y)?, positive(r, 64)?, n(seed)?],
                c(col)?,
            ),
            ("texture", [from, pct, seed, col]) => Brush(
                k.into(),
                vec![c(from)? as i32, positive(pct, 100)?, n(seed)?],
                c(col)?,
            ),
            ("shade" | "rimlight" | "shadow", [x, y, col]) => {
                Brush(k.into(), vec![n(x)?, n(y)?], c(col)?)
            }
            ("light", [x, y, r, from, col]) => Brush(
                k.into(),
                vec![n(x)?, n(y)?, positive(r, 1024)?, c(from)? as i32],
                c(col)?,
            ),
            ("glow", [k, r, from, to]) => Glow(id(k)?, positive(r, 1024)?, c(from)?, c(to)?),
            ("reset", [kind]) if matches!(kind.as_str(), Some("weather" | "clips" | "rig")) => {
                Reset(id(kind)?)
            }
            ("preset", [k, action, x, y, dx, dy]) => {
                Preset(id(k)?, id(action)?, [n(x)?, n(y)?, n(dx)?, n(dy)?])
            }
            ("follow", [name]) => Follow(id(name)?),
            ("limb", [a, b, r, col]) => Limb(id(a)?, id(b)?, positive(r, 32)?, c(col)?),
            ("chain", [root, len, r, spring, drag, col]) => Chain(
                id(root)?,
                [
                    positive(len, 512)?,
                    positive(r, 32)?,
                    positive(spring, 200)?,
                    positive(drag, 100)?,
                ],
                c(col)?,
            ),
            ("particles", [kind, x, y, count, speed, life, seed, col])
                if matches!(
                    kind.as_str(),
                    Some(
                        "burst"
                            | "rain"
                            | "snow"
                            | "fire"
                            | "smoke"
                            | "leaves"
                            | "dust"
                            | "water"
                            | "magic"
                    )
                ) =>
            {
                Particles(
                    id(kind)?,
                    [
                        n(x)?,
                        n(y)?,
                        positive(count, 1024)?,
                        positive(speed, 512)?,
                        positive(life, 8192)?,
                        n(seed)?,
                    ],
                    c(col)?,
                )
            }
            _ => return Ok(None),
        };
        Ok(Some(op))
    }
}
fn random(seed: &mut u32, max: i32) -> i32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed as u64 * max as u64) >> 32) as i32
}
impl Raster<'_> {
    fn taper(&mut self, x: i32, y: i32, u: i32, v: i32, r: i32, c: u8) {
        let count = (x - u).abs().max((y - v).abs()).max(1);
        for j in 0..=count {
            let radius = (r - 1) * (count - j) / count;
            let a = x + (u - x) * j / count;
            let b = y + (v - y) * j / count;
            for dy in -radius..=radius {
                let dx = (((radius * radius - dy * dy) as f64).sqrt()) as i32;
                self.span(a - dx, a + dx + 1, b + dy, c)
            }
        }
    }
    pub(super) fn brush(&mut self, k: &str, p: &[i32], c: u8, ox: i32, oy: i32) {
        let (x, y) = (p[0] - ox, p[1] - oy);
        match k {
            "taper" => self.taper(x, y, p[2] - ox, p[3] - oy, p[4], c),
            "curve" => {
                let (mut a, mut b) = (x, y);
                for i in 1..=256 {
                    let t = i as f64 / 256.;
                    let q = 1. - t;
                    let pos = |n: usize| {
                        (q * q * p[n] as f64
                            + 2. * q * t * p[n + 2] as f64
                            + t * t * p[n + 4] as f64)
                            .round() as i32
                    };
                    let (u, v) = (pos(0) - ox, pos(1) - oy);
                    self.line(a, b, u, v, c);
                    a = u;
                    b = v;
                }
            }
            "cluster" => {
                let r = p[2];
                let mut seed = p[3] as u32;
                for _ in 0..9 {
                    let u = x + random(&mut seed, 2 * r + 1) - r;
                    let v = y + random(&mut seed, 2 * r + 1) - r;
                    self.paint("ellipse", &[u - r / 2, v - r / 2, r, r], c)
                }
            }
            _ => {
                let src = self.pix.clone();
                let h = src.len() as i32 / self.w;
                let width = self.w;
                let get = |a: i32, b: i32| {
                    if a < 0 || b < 0 || a >= width || b >= h {
                        0
                    } else {
                        src[(b * width + a) as usize]
                    }
                };
                let mut seed = *p.last().unwrap() as u32;
                for b in self.clip[1]..self.clip[3] {
                    for a in self.clip[0]..self.clip[2] {
                        let old = get(a, b);
                        let hit = match k {
                            "texture" => old as i32 == p[0] && random(&mut seed, 100) < p[1],
                            "light" => {
                                old as i32 == p[3] && (a - x).pow(2) + (b - y).pow(2) <= p[2] * p[2]
                            }
                            "shadow" => old == 0 && get(a - p[0], b - p[1]) != 0,
                            "rimlight" => old != 0 && get(a + p[0], b + p[1]) == 0,
                            _ => old != 0 && get(a - p[0], b - p[1]) == 0,
                        };
                        if hit {
                            self.put(a, b, c)
                        }
                    }
                }
            }
        }
    }
}
impl State {
    fn times(&self) -> Vec<(String, i32)> {
        let mut t = 0;
        self.frames
            .iter()
            .map(|f| {
                let v = (f.id.clone(), t);
                t += i32::from(f.ms);
                v
            })
            .collect()
    }
    fn track(&self, k: &str) -> Result<Vec<[i32; 2]>> {
        let points = self.studio.anchors.get(k).ok_or("missing anchor")?;
        let times = self.times();
        let keys: Vec<_> = times
            .iter()
            .filter_map(|(id, t)| points.get(id).map(|p| (*t, *p)))
            .collect();
        if keys.is_empty() {
            return err("empty track");
        }
        Ok(times
            .iter()
            .map(|(_, t)| {
                let i = keys.partition_point(|(u, _)| u < t);
                if i == 0 {
                    return keys[0].1;
                }
                if i == keys.len() {
                    return keys[i - 1].1;
                }
                let (a, p) = keys[i - 1];
                let (b, q) = keys[i];
                let u = (t - a) as f64 / (b - a) as f64;
                std::array::from_fn(|j| (p[j] as f64 + (q[j] - p[j]) as f64 * u).round() as i32)
            })
            .collect())
    }
    pub(super) fn studio_run(
        &mut self,
        f: &str,
        l: &str,
        cmd: Command,
        sel: &mut [i32; 4],
        mask: &mut Vec<String>,
    ) -> Result<()> {
        match cmd {
            Biped(v) => self.motion_edit(f, v)?,
            Reset(kind) => match kind.as_str() {
                "weather" => {
                    self.studio.wind = 0;
                    self.studio.gusts.clear();
                    self.studio.obstacles.clear();
                }
                "clips" => self.studio.clips.clear(),
                _ => {
                    self.studio.anchors.clear();
                    self.studio.contacts.clear();
                    self.studio.bones.clear();
                }
            },
            Preset(name, action, [x, y, dx, dy]) => {
                // Normalized trajectories. Different roots can reuse an action at different scales.
                let path: &[[i32; 3]] = match action.as_str() {
                    "breath" => &[
                        [0, 0, 0],
                        [40, 0, -100],
                        [55, 0, -100],
                        [90, 0, 0],
                        [100, 0, 0],
                    ],
                    "walk" => &[
                        [0, 100, 0],
                        [25, 0, 0],
                        [50, -100, 0],
                        [75, 0, -100],
                        [100, 100, 0],
                    ],
                    "run" => &[
                        [0, 100, 0],
                        [20, 0, 0],
                        [40, -100, -35],
                        [60, -70, -100],
                        [80, 40, -75],
                        [100, 100, 0],
                    ],
                    "jump" => &[
                        [0, 0, 0],
                        [13, 0, 18],
                        [25, 15, -52],
                        [45, 45, -100],
                        [55, 55, -100],
                        [75, 85, -52],
                        [88, 100, 19],
                        [100, 100, 0],
                    ],
                    "turn" => &[
                        [0, 0, 0],
                        [20, -10, 5],
                        [65, 90, -70],
                        [83, 104, -100],
                        [100, 100, -100],
                    ],
                    "sit" => &[[0, 0, 0], [22, 28, -5], [80, 100, 108], [100, 100, 100]],
                    "stand" => &[[0, 0, 0], [26, 36, 8], [82, 100, -105], [100, 100, -100]],
                    "reach" | "hug" => &[[0, 0, 0], [20, -8, 6], [66, 100, -100], [100, 100, -100]],
                    "wave" => &[
                        [0, 0, 0],
                        [20, 100, -70],
                        [40, -85, -100],
                        [60, 85, -75],
                        [80, -75, -100],
                        [100, 0, 0],
                    ],
                    "blink" => &[
                        [0, 0, 0],
                        [20, 0, 100],
                        [37, 0, 100],
                        [70, 0, 0],
                        [100, 0, 0],
                    ],
                    "talk" => &[
                        [0, 0, 0],
                        [21, 0, 65],
                        [42, 0, 10],
                        [65, 0, 100],
                        [88, 0, 0],
                        [100, 0, 0],
                    ],
                    "react" => &[[0, 0, 0], [30, -100, -100], [55, -85, -80], [100, 0, 0]],
                    _ => return err("unknown motion preset"),
                };
                if self.frames.len() < 2 {
                    return err("create timeline first");
                }
                let times = self.times();
                let end = times.last().unwrap().1 as i64;
                let mut data = Map::new();
                for (f, t) in times {
                    let u = 100. * t as f64 / end as f64;
                    let b = path
                        .partition_point(|p| (p[0] as f64) < u)
                        .max(1)
                        .min(path.len() - 1);
                    let a = path[b - 1];
                    let b = path[b];
                    let t = (u - a[0] as f64) / (b[0] - a[0]) as f64;
                    let point = |i: usize, amp: i32| {
                        ((a[i] as f64 + (b[i] - a[i]) as f64 * t) * amp as f64 / 100.).round()
                            as i32
                    };
                    data.insert(f, [x + point(1, dx), y + point(2, dy)]);
                }
                self.studio.anchors.insert(name, data);
            }
            Clip(k, ops) => {
                self.studio.clips.insert(k, ops);
            }
            Use(_) => return err("use must be a top-level operation"),
            At(..) => return err("at needs batch scope"),
            Note(k, v) => {
                self.studio.notes.insert(k, v);
            }
            Anchor(k, v) => {
                self.studio
                    .anchors
                    .entry(k)
                    .or_default()
                    .insert(f.into(), v);
            }
            Contact(k, v) => {
                self.studio.contacts.insert(k, v);
            }
            Bone(k, b, d) => {
                self.studio.bones.insert(k, (b, d));
            }
            Wind(v) => self.studio.wind = v,
            Gust(g) => self.studio.gusts.push(g),
            Obstacle(r) => self.studio.obstacles.push(r),
            Variant(dst, src, x) => {
                let mut rows = self.stamps.get(&src).ok_or("unknown stamp")?.clone();
                if x {
                    for row in &mut rows {
                        *row = row.chars().rev().collect()
                    }
                } else {
                    rows.reverse()
                }
                self.stamps.insert(dst, rows);
            }
            Timeline(count, fps) => {
                if self.frames.len() != 1 {
                    return err("timeline needs one starting frame");
                }
                for i in 1..count {
                    self.run(
                        f,
                        l,
                        Op::Duplicate(format!("f{}", i + 1), f.into(), false),
                        sel,
                        mask,
                    )?
                }
                for (i, frame) in self.frames.iter_mut().enumerate() {
                    let i = i as u32;
                    frame.ms =
                        (((i + 1) * 1000 + fps / 2) / fps - (i * 1000 + fps / 2) / fps) as u16
                }
            }
            Scatter(stamp, [x, y, w, h, count, seed]) => {
                let rows = self.stamps.get(&stamp).ok_or("unknown stamp")?;
                if rows.len() * rows[0].len() * count as usize > 4_000_000 {
                    return err("scatter exceeds pixel budget");
                }
                let mut rng = seed as u32;
                for _ in 0..count {
                    self.run(
                        f,
                        l,
                        Op::Stamp(
                            stamp.clone(),
                            x + random(&mut rng, w),
                            y + random(&mut rng, h),
                        ),
                        sel,
                        mask,
                    )?
                }
            }
            cmd => {
                if self.layers.iter().any(|a| a.id == l && a.locked) {
                    return err("layer locked");
                }
                if let Brush(k, p, c) = cmd {
                    let key = self.placement(f, l)?;
                    let cel = &self.cels[&key];
                    let [x, y] = cel.offset;
                    let mut r = Raster {
                        w: self.w as i32,
                        pix: Arc::make_mut(self.data.get_mut(&cel.data).unwrap()),
                        clip: [
                            (sel[0] - x).max(0),
                            (sel[1] - y).max(0),
                            (sel[0] + sel[2] - x).min(self.w as i32),
                            (sel[1] + sel[3] - y).min(self.h as i32),
                        ],
                        mask,
                        mask_origin: [sel[0] - x, sel[1] - y],
                    };
                    r.brush(&k, &p, c, x, y);
                    return Ok(());
                }
                if !mask.is_empty() || *sel != [0, 0, self.w as i32, self.h as i32] {
                    return err("simulation needs a whole layer");
                }
                let times = self.times();
                let track = match &cmd {
                    Glow(k, ..) | Chain(k, ..) | Follow(k) | Limb(k, ..) => self.track(k)?,
                    _ => vec![],
                };
                let ends = if let Limb(_, k, ..) = &cmd {
                    self.track(k)?
                } else {
                    vec![]
                };
                let mut tick = 0;
                let (mut dx, mut velocity) = (0.0_f64, 0.0_f64);
                let mut last_velocity = 0.;
                for (i, (frame, ms)) in times.iter().enumerate() {
                    if let Follow(_) = &cmd {
                        self.run(
                            frame,
                            l,
                            Op::Offset(track[i][0] - track[0][0], track[i][1] - track[0][1]),
                            sel,
                            mask,
                        )?;
                        continue;
                    }
                    let key = self.placement(frame, l)?;
                    let cel = &self.cels[&key];
                    if self.cels.values().filter(|v| v.data == cel.data).count() > 1 {
                        return err("detach simulation targets first");
                    }
                    let [ox, oy] = cel.offset;
                    let mut r = Raster {
                        w: self.w as i32,
                        pix: Arc::make_mut(self.data.get_mut(&cel.data).unwrap()),
                        clip: [0, 0, self.w as i32, self.h as i32],
                        mask: &[],
                        mask_origin: [0, 0],
                    };
                    match &cmd {
                        Glow(_, radius, from, to) => r.brush(
                            "light",
                            &[track[i][0], track[i][1], *radius, *from as i32],
                            *to,
                            ox,
                            oy,
                        ),
                        Limb(_, _, width, col) => r.taper(
                            track[i][0] - ox,
                            track[i][1] - oy,
                            ends[i][0] - ox,
                            ends[i][1] - oy,
                            *width,
                            *col,
                        ),
                        Chain(_, [len, width, spring, drag], col) => {
                            let [x, y] = track[i];
                            let vx = if i == 0 {
                                0.
                            } else {
                                (x - track[i - 1][0]) as f64 * 1000. / (ms - times[i - 1].1) as f64
                            };
                            velocity -= vx - last_velocity;
                            last_velocity = vx;
                            let limit = *len as f64 * 0.94;
                            let end_tick = (*ms * 120 + 500) / 1000;
                            while tick < end_tick {
                                let air = self.studio.air(tick as f64 / 120.);
                                if dx.abs() < 0.001
                                    && velocity.abs() < 0.001
                                    && air == 0.
                                    && vx == 0.
                                    && self.studio.gusts.is_empty()
                                {
                                    tick = end_tick;
                                    break;
                                }
                                velocity +=
                                    (air - vx - *spring as f64 * dx - *drag as f64 * velocity)
                                        / 120.;
                                dx = (dx + velocity / 120.).clamp(-limit, limit);
                                tick += 1
                            }
                            // Arc-length stepping. Stop at an obstacle rather than drawing through it.
                            let mut last = (x, y);
                            let (mut px, mut py) = (0.0_f64, 0.0_f64);
                            for j in 1..=*len {
                                let u = j as f64 / *len as f64;
                                let bend = dx / limit;
                                let theta = bend * (0.35 + u * 1.1);
                                px += theta.sin();
                                py += theta.cos();
                                let ax = x + px.round() as i32;
                                let ay = y + py.round() as i32;
                                let rr = 1 + (*width - 1) * (*len - j) / *len;
                                if self.studio.obstacles.iter().any(|&[a, b, w, h]| {
                                    ax + rr > a && ax - rr < a + w && ay + rr > b && ay - rr < b + h
                                }) {
                                    break;
                                }
                                r.taper(last.0 - ox, last.1 - oy, ax - ox, ay - oy, rr, *col);
                                last = (ax, ay)
                            }
                        }
                        Particles(kind, [x, y, count, speed, life, seed], col) => {
                            let mut rng = *seed as u32;
                            let sec = *ms as f64 / 1000.;
                            let wind = self.studio.air(sec);
                            for _ in 0..*count {
                                let angle = random(&mut rng, 6283) as f64 / 1000.;
                                let v =
                                    *speed as f64 * (0.5 + random(&mut rng, 500) as f64 / 1000.);
                                let age = if kind == "burst" {
                                    if *ms >= *life {
                                        continue;
                                    }
                                    *ms
                                } else {
                                    (ms + random(&mut rng, *life)) % life
                                };
                                let t = age as f64 / 1000.;
                                let (a, b) = match kind.as_str() {
                                    "fire" | "smoke" => (angle.cos() * v * t * 0.25, -v * t),
                                    "snow" | "rain" | "leaves" => (
                                        random(&mut rng, self.w as i32) as f64
                                            + if kind == "rain" {
                                                0.
                                            } else {
                                                (angle + t * 3.).sin() * 3.
                                            },
                                        v * t,
                                    ),
                                    "magic" => (
                                        (angle + 4. * t).cos() * v * t,
                                        (angle + 4. * t).sin() * v * t,
                                    ),
                                    "dust" => (v * t, angle.cos() * 3.),
                                    _ => (angle.cos() * v * t, angle.sin() * v * t + 32. * t * t),
                                };
                                let px = x - ox + (a + wind * t * 0.09).round() as i32;
                                let py = y - oy + b.round() as i32;
                                if kind == "rain" {
                                    r.line(px, py, px, py + 2, *col)
                                } else {
                                    r.put(px, py, *col)
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
        Ok(())
    }
}
impl State {
    pub fn diagnostics(&self) -> Result<Value> {
        self.scan().map(|(report, _)| report)
    }
    fn scan(&self) -> Result<(Value, Vec<usize>)> {
        let mut issues = vec![];
        let mut skips = vec![];
        let times = self.times();
        if self.studio.contacts.is_empty() {
            skips.push("contact")
        }
        if self.studio.bones.is_empty() {
            skips.push("bones")
        }
        for (k, [floor, speed]) in &self.studio.contacts {
            let points = self
                .studio
                .anchors
                .get(k)
                .ok_or("contact requires anchor")?;
            let mut start = None;
            for (f, t) in &times {
                if let Some([x, y]) = points.get(f) {
                    let world = *x as i64 + (*t as i64 * *speed as i64) / 1000;
                    let delta = world - *start.get_or_insert(world);
                    if delta.abs() > 1 {
                        issues.push(json!([f, "slide", k, delta]))
                    }
                    if y != floor {
                        issues.push(json!([f, "ground", k, y - floor]))
                    }
                } else {
                    start = None
                }
            }
        }
        for (a, (b, d)) in &self.studio.bones {
            let u = self.track(a)?;
            let v = self.track(b)?;
            for (i, (f, _)) in times.iter().enumerate() {
                let len = ((u[i][0] - v[i][0]) as f64).hypot((u[i][1] - v[i][1]) as f64);
                if (len - *d as f64).abs() > 1. {
                    issues.push(json!([f, "length", a, b, len.round()]))
                }
            }
        }
        let mut previous = Vec::<u8>::new();
        let mut last = vec![];
        let mut first = vec![];
        let mut steps = vec![0usize];
        for (i, (f, _)) in times.iter().enumerate() {
            let pixels = self.render(f);
            if !previous.is_empty() {
                // Reversions at an isolated pixel are worth a closer look. Never erase automatically.
                let mut count = 0;
                for (j, ((a, b), c)) in previous
                    .chunks_exact(4)
                    .zip(last.chunks_exact(4))
                    .zip(pixels.chunks_exact(4))
                    .enumerate()
                {
                    if a == c
                        && a != b
                        && j >= self.w
                        && j + self.w < self.w * self.h
                        && j % self.w != 0
                        && j % self.w + 1 < self.w
                        && [
                            j - 1,
                            j + 1,
                            j - self.w,
                            j + self.w,
                            j - self.w - 1,
                            j - self.w + 1,
                            j + self.w - 1,
                            j + self.w + 1,
                        ]
                        .iter()
                        .all(|n| {
                            let range = n * 4..n * 4 + 4;
                            last[range.clone()] == previous[range.clone()]
                                && last[range.clone()] == pixels[range]
                        })
                    {
                        if count == 0 {
                            issues.push(json!([times[i - 1].0, "flash", j % self.w, j / self.w]))
                        }
                        count += 1;
                    }
                }
            }
            for layer in &self.layers {
                if let Some(c) = self.cels.get(&format!("{f}/{}", layer.id)) {
                    if c.offset != [0, 0]
                        && self.data[&c.data].iter().enumerate().any(|(i, k)| {
                            let x = (i % self.w) as i32 + c.offset[0];
                            let y = (i / self.w) as i32 + c.offset[1];
                            *k != 0 && (x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32)
                        })
                    {
                        issues.push(json!([f, "clipped", layer.id]))
                    }
                }
            }
            if first.is_empty() {
                first = pixels.clone()
            } else {
                let d = distance(&last, &pixels);
                steps.push(d);
                if d == 0 {
                    issues.push(json!([f, "possible_hold"]))
                }
            }
            previous = last;
            last = pixels;
        }
        if self.play == "loop" && steps.len() > 1 {
            let mut sorted = steps[1..].to_vec();
            sorted.sort_unstable();
            if distance(&first, &last) > 3 * sorted[sorted.len() / 2].max(1) {
                issues.push(json!([times[0].0, "loop_jump"]))
            }
        }
        let total = issues.len();
        issues.sort_by_key(|v| match v[1].as_str() {
            Some("possible_hold") => 2,
            Some("flash") => 1,
            _ => 0,
        });
        issues.truncate(32);
        Ok((
            json!({"warnings":issues,"total":total,"skipped":skips}),
            steps,
        ))
    }
    pub fn review(&self, limit: usize, mode: &str) -> Result<(Vec<u8>, Value)> {
        if !(2..=12).contains(&limit) {
            return err("count must be 2..12");
        }
        let (mut report, steps) = self.scan()?;
        let times = self.times();
        let mut chosen = vec![0usize];
        if times.len() > 1 {
            chosen.push(times.len() - 1);
        }
        let warnings = report["warnings"].as_array().unwrap();
        // Keep both ends. Balance high pixel change and warning severity with temporal coverage.
        while chosen.len() < limit.min(times.len()) {
            let candidate = (1..times.len() - 1)
                .filter(|i| !chosen.contains(i))
                .max_by_key(|&i| {
                    let separation = chosen
                        .iter()
                        .map(|&j| times[i].1.abs_diff(times[j].1))
                        .min()
                        .unwrap();
                    let weight = warnings
                        .iter()
                        .filter(|w| w[0] == times[i].0)
                        .map(|w| match w[1].as_str() {
                            Some("possible_hold") => 1,
                            Some("flash") => 2,
                            _ => 8,
                        })
                        .max()
                        .unwrap_or(1);
                    (steps[i] as u64 + 1) * weight * separation as u64
                })
                .unwrap();
            chosen.push(candidate);
        }
        chosen.sort_unstable();
        let ranked: Vec<_> = chosen.into_iter().enumerate().collect();
        report["warnings"].as_array_mut().unwrap().truncate(4);
        let cols = ranked.len().min(4);
        let width = cols * self.w;
        let height = ranked.len().div_ceil(cols) * self.h;
        if width * height > 4_000_000 {
            return err("reduce review count");
        }
        let mut data = vec![0; width * height * 4];
        let mut ids = vec![];
        for (slot, (_, i)) in ranked.into_iter().enumerate() {
            let f = &self.frames[i];
            let mut p = self.render(&f.id);
            if mode == "difference" && i > 0 {
                let prev = self.render(&self.frames[i - 1].id);
                for (a, b) in p.chunks_exact_mut(4).zip(prev.chunks_exact(4)) {
                    if a == b {
                        a.fill(0)
                    } else if a[3] == 0 {
                        a.copy_from_slice(&[255, 50, 100, 255])
                    }
                }
            }
            if mode == "lighting" {
                for pixel in p.chunks_exact_mut(4) {
                    let l = ((pixel[0] as u32 * 54 + pixel[1] as u32 * 183 + pixel[2] as u32 * 19)
                        >> 8) as u8;
                    pixel[..3].fill(l)
                }
            }
            if mode == "motion" {
                for name in self.studio.anchors.keys() {
                    let [x, y] = self.track(name)?[i];
                    if x >= 0 && y >= 0 && x < self.w as i32 && y < self.h as i32 {
                        let k = (y as usize * self.w + x as usize) * 4;
                        p[k..k + 4].copy_from_slice(&[255, 0, 180, 255])
                    }
                }
            }
            for (y, row) in p.chunks_exact(self.w * 4).enumerate() {
                let k = ((slot / cols * self.h + y) * width + slot % cols * self.w) * 4;
                data[k..k + row.len()].copy_from_slice(row)
            }
            ids.push(json!([f.id, f.ms]));
        }
        Ok((
            output::png(width, height, &data)?,
            json!({"mode":mode,"poses":ids,"columns":cols,"diagnostics":report}),
        ))
    }
}
fn distance(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(p, q)| p != q)
        .count()
}
impl Command {
    pub(super) fn cost(&self, s: &State) -> usize {
        let n = s.frames.len();
        match self {
            Biped(_) => 1000000,
            Chain(_, v, _) => {
                n * v[0] as usize * (v[1] as usize + 1)
                    + s.frames.iter().map(|f| f.ms as usize).sum::<usize>() / 8
                        * (s.studio.gusts.len() + 1)
            }
            Glow(..) => n * s.w * s.h,
            Particles(_, v, _) => n * v[2] as usize,
            Limb(_, _, r, _) => n * 16384 * *r as usize,
            Brush(k, p, _) if k == "taper" => 16384 * p[4] as usize,
            Brush(..) => s.w * s.h,
            Scatter(k, v) => s
                .stamps
                .get(k)
                .map_or(1, |r| r.len() * r[0].len() * v[4] as usize),
            _ => 1,
        }
    }
}
impl State {
    pub(super) fn validate_studio(&self) -> Result<()> {
        let s = &self.studio;
        if let Some(r) = &s.biped {
            r.check()?;
        }
        let bounded = |p: &[i32]| p.iter().all(|n| n.unsigned_abs() <= 8192);
        if s.clips.len() > 64
            || s.clips.iter().any(|(k, list)| {
                !valid_id(k)
                    || list.len() > 128
                    || list.iter().any(|v| {
                        !v.is_array()
                            || matches!(v[0].as_str(), Some("use" | "clip" | "bake" | "at"))
                    })
                    || serde_json::to_string(list).map_or(true, |v| v.len() > 32768)
            })
            || s.anchors.len() > 128
            || s.notes.len() > 128
            || s.contacts.len() > 128
            || s.bones.len() > 128
            || s.obstacles.len() > 64
            || s.gusts.len() > 64
            || s.wind.unsigned_abs() > 8192
            || s.notes.iter().any(|(k, v)| !valid_id(k) || v.len() > 512)
            || s.contacts
                .iter()
                .any(|(k, v)| !s.anchors.contains_key(k) || !bounded(v))
            || s.bones.iter().any(|(a, (b, d))| {
                !s.anchors.contains_key(a) || !s.anchors.contains_key(b) || !(1..=1024).contains(d)
            })
            || s.anchors.iter().any(|(k, v)| {
                !valid_id(k)
                    || v.is_empty()
                    || v.iter()
                        .any(|(f, p)| !bounded(p) || !self.frames.iter().any(|a| &a.id == f))
            })
            || s.obstacles
                .iter()
                .any(|v| !bounded(v) || v[2] <= 0 || v[3] <= 0)
            || s.gusts
                .iter()
                .any(|v| !bounded(v) || v[0] < 0 || v[0] >= v[1])
        {
            return err("invalid studio tracks, limits or constraints");
        }
        Ok(())
    }
}
