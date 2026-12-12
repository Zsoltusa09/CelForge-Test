//! Optional side-view biped guide. Pose units are native pixels and milliseconds.
use super::*;
type P = [f64; 2];
fn plus([x, y]: P, [a, b]: P) -> P {
    [x + a, y + b]
}
fn grid([x, y]: P) -> [i32; 2] {
    [x.round() as i32, y.round() as i32]
}
fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    pub lengths: P,
    pub pole: i8,
    pub reach: P,
}
impl Chain {
    pub fn solve(&self, start: P, target: P) -> (P, P, f64) {
        let [a, b] = self.lengths;
        let d = dist(start, target);
        let l = d.clamp(
            (a - b).abs().max(self.reach[0]).max(1e-6),
            (a + b).min(self.reach[1]),
        );
        let [x, y] = if d < 1e-8 {
            [0., 1.]
        } else {
            [(target[0] - start[0]) / d, (target[1] - start[1]) / d]
        };
        let u = ((a * a - b * b + l * l) / (2. * l)).clamp(-a, a);
        let v = (a * a - u * u).max(0.).sqrt() * self.pole as f64;
        let end = plus(start, [l * x, l * y]);
        (
            plus(start, [u * x + v * y, u * y - v * x]),
            end,
            dist(end, target),
        )
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    phase: String,
    ms: u16,
    stance: [bool; 2],
    curve: String,
    // hip drop, arm swing, near/far sole offsets, bag drop, preview lift
    pose: [f64; 8],
}
const ORDER: [&str; 6] = [
    "far_arm", "far_leg", "near_leg", "coat", "satchel", "near_arm",
];
const JOINTS: [&str; 13] = [
    "root",
    "pelvis",
    "chest",
    "head",
    "hand",
    "elbow",
    "knee",
    "sole",
    "far_hand",
    "far_elbow",
    "far_knee",
    "far_sole",
    "bag",
];
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    action: String,
    root: P,
    pelvis: P,
    chest: P,
    head: P,
    shoulder: P,
    bag: P,
    legs: [Chain; 2],
    arms: [Chain; 2],
    order: [String; 6],
    speed: f64,
    stride: f64,
    lean: f64,
    bounce: f64,
    cadence: f64,
    keys: Vec<Key>,
    overrides: Map<String, Map<String, P>>,
    #[serde(default)]
    baked: Option<u64>,
}
impl Rig {
    fn new(action: &str, opts: &Value, root: P) -> Result<Self> {
        let leg = Chain {
            lengths: [5.15, 5.15],
            pole: 1,
            reach: [1., 10.3],
        };
        let arm = Chain {
            lengths: [3., 3.],
            pole: -1,
            reach: [1., 6.],
        };
        let mut r = Self {
            action: action.into(),
            root,
            pelvis: [0., -9.],
            chest: [0., -5.],
            head: [0., -6.],
            shoulder: [-1., 1.],
            bag: [-4., 1.],
            legs: [leg.clone(), leg],
            arms: [arm.clone(), arm],
            order: ORDER.map(String::from),
            speed: 20.,
            stride: 1.,
            lean: 0.,
            bounce: 1.,
            cadence: 1.,
            keys: vec![],
            overrides: Map::new(),
            baked: None,
        };
        let mut add = |phase: &str, ms, stance, pose| {
            r.keys.push(Key {
                phase: phase.into(),
                ms,
                stance,
                curve: "ease".into(),
                pose,
            })
        };
        let (n, f, b, a) = ([true, false], [false, true], [true, true], [false, false]);
        match action {
            "walk" => {
                add("contact", 100, n, [0., -47., 4., 0., -4., 0., 0., 0.]);
                add("down", 100, n, [1., -30., 2., 0., -2., -3., 0., 0.]);
                add("pass", 100, n, [0., 0., 0., 0., 3., -4., 1., 0.]);
                add("rise", 100, n, [-1., 32., -2., 0., 4., -2., 0., 0.]);
                add("contact", 100, f, [0., 47., -4., 0., 4., 0., -1., 0.]);
                add("down", 100, f, [1., 30., -2., -3., 2., 0., 0., 0.]);
                add("pass", 100, f, [0., 0., 3., -4., 0., 0., 1., 0.]);
                add("rise", 100, f, [-1., -32., 4., -2., -2., 0., 0., 0.]);
            }
            "run" => {
                r.speed = 50.;
                r.lean = 2.;
                add("land", 80, n, [0., -94., 4., 0., -5., -4., -1., 0.]);
                add("compress", 80, n, [2., -57., 0., 0., -3., -6., 0., 0.]);
                add("push", 80, n, [0., 10., -4., 0., 3., -5., 2., 0.]);
                add("flight", 80, a, [-2., 40., -6., -3., 6., -3., 0., 0.]);
                add("land", 80, f, [0., 54., -5., -4., 4., 0., -1., 0.]);
                add("compress", 80, f, [2., 17., -3., -6., 0., 0., 0., 0.]);
                add("push", 80, f, [0., -50., 3., -5., -4., 0., 2., 0.]);
                add("flight", 80, a, [-2., -85., 6., -3., -6., -3., 0., 0.]);
            }
            "idle" => {
                r.speed = 0.;
                add("rest", 600, b, [0., -26., -3., 0., 3., 0., 0., 0.]);
                add("inhale", 160, b, [-0.3, -22., -3., 0., 3., 0., 0., 0.]);
                add("peak", 220, b, [-0.8, -19., -3., 0., 3., 0., 0., 0.]);
                add("release", 250, b, [-0.2, -23., -3., 0., 3., 0., -1., 0.]);
                r.keys[0].curve = "hold".into();
            }
            "jump" => {
                r.speed = 0.;
                add("anticipate", 160, b, [3., -70., -2., 0., 2., 0., 1., 0.]);
                add("extend", 70, b, [-1., 32., -2., 0., 2., 0., 2., 0.]);
                add("ascend", 100, a, [0., 78., -3., -2., 3., -4., 1., 6.]);
                add("apex", 120, a, [0., 98., -3., -5., 4., -5., -2., 9.]);
                add("descend", 100, a, [0., 57., -3., -3., 4., -2., -2., 6.]);
                add("contact", 55, b, [0., 17., -2., 0., 2., 0., -1., 0.]);
                add("compress", 115, b, [3., -51., -2., 0., 2., 0., 0., 0.]);
                add("recover", 260, b, [0., -22., -2., 0., 2., 0., 1., 0.]);
            }
            _ => return err("unknown action"),
        }
        let mut v = json!(r);
        for (k, x) in opts.as_object().ok_or("expected options")? {
            if matches!(k.as_str(), "action" | "baked") {
                return err("reserved field");
            }
            v[k] = x.clone()
        }
        let r: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        r.check()?;
        Ok(r)
    }
    pub(super) fn check(&self) -> Result<()> {
        let bounded = |p: &P| p.iter().all(|x| x.abs() <= 2048.);
        if !matches!(self.action.as_str(), "walk" | "run" | "idle" | "jump")
            || self.keys.is_empty()
            || self.keys.len() > 32
            || self.speed.abs() > 512.
            || self.lean.abs() > 32.
            || self.bounce.abs() > 4.
            || self.stride.abs() > 4.
            || !(0.1..=8.).contains(&self.cadence)
            || [
                self.root,
                self.pelvis,
                self.chest,
                self.head,
                self.shoulder,
                self.bag,
            ]
            .iter()
            .any(|p| !bounded(p))
            || self.legs.iter().chain(&self.arms).any(|c| {
                let [a, b] = c.lengths;
                !matches!(c.pole, -1 | 1)
                    || !(0.1..=256.).contains(&a)
                    || !(0.1..=256.).contains(&b)
                    || c.reach[0] < 0.
                    || c.reach[0].max((a - b).abs()).max(1e-6) > c.reach[1].min(a + b)
            })
            || ORDER.iter().any(|id| !self.order.iter().any(|x| x == id))
            || self.overrides.len() > 128
            || self.overrides.iter().any(|(id, m)| {
                !valid_id(id)
                    || m.iter()
                        .any(|(k, p)| !JOINTS.contains(&k.as_str()) || !bounded(p))
            })
            || self.keys.iter().any(|k| {
                k.ms == 0
                    || !valid_id(&k.phase)
                    || !matches!(k.curve.as_str(), "hold" | "linear" | "ease")
                    || k.pose.iter().any(|v| v.abs() > 256.)
            })
        {
            return err("invalid biped bounds, curve, chain, joint or layer order");
        }
        Ok(())
    }
    fn ms(&self, i: usize) -> u16 {
        (self.keys[i].ms as f64 / self.cadence).round().max(1.) as u16
    }
    fn time(&self, i: usize) -> u32 {
        (0..i).map(|j| self.ms(j) as u32).sum()
    }
    fn once(&self) -> bool {
        self.action == "jump"
    }
    fn prev(&self, i: usize) -> usize {
        if i > 0 {
            i - 1
        } else if self.once() {
            0
        } else {
            self.keys.len() - 1
        }
    }
    fn sample(&self, t: u32) -> Pose {
        let len = self.keys.len();
        let total = self.time(len);
        let t = if self.once() {
            t.min(total - 1)
        } else {
            t % total
        };
        let i = (0..len).find(|j| self.time(j + 1) > t).unwrap();
        let k = &self.keys[i];
        let id = format!("f{}", i + 1);
        let j = if i + 1 < len {
            i + 1
        } else if self.once() {
            i
        } else {
            0
        };
        let dt = t - self.time(i);
        let u = dt as f64 / self.ms(i) as f64;
        let w = match k.curve.as_str() {
            "hold" => 0.,
            "linear" => u,
            _ => u * u * (3. - 2. * u),
        };
        let mut z = k.pose;
        for (a, b) in z.iter_mut().zip(self.keys[j].pose) {
            *a += (b - *a) * w;
        }
        let mut p = Pose {
            index: i,
            joints: Map::new(),
            error: [0.; 4],
            lift: z[7],
        };
        let mut put = |name: &str, v: P| {
            let v = self
                .overrides
                .get(&id)
                .and_then(|m| m.get(name))
                .copied()
                .unwrap_or(v);
            p.joints.insert(name.into(), v);
            v
        };
        let root = put("root", self.root);
        let hip = put(
            "pelvis",
            plus(plus(root, self.pelvis), [0., z[0] * self.bounce]),
        );
        let chest = put(
            "chest",
            plus(
                plus(hip, self.chest),
                [
                    self.lean,
                    if self.action == "idle" {
                        z[0] * 0.5
                    } else {
                        0.
                    },
                ],
            ),
        );
        put("head", plus(chest, self.head));
        put("bag", plus(plus(hip, self.bag), [0., z[6]]));
        for side in 0..2 {
            let prefix = if side == 0 { "" } else { "far_" };
            let at = 2 + 2 * side;
            let mut foot = plus(root, [z[at] * self.stride, z[at + 1]]);
            if k.stance[side] {
                let mut first = i;
                let mut elapsed = dt;
                for _ in 1..len {
                    let last = self.prev(first);
                    if last == first || !self.keys[last].stance[side] {
                        break;
                    }
                    first = last;
                    elapsed += self.ms(first) as u32;
                }
                if self.keys.iter().all(|key| key.stance[side]) {
                    first = 0;
                    elapsed = t;
                }
                let a = self.keys[first].pose;
                foot = plus(
                    self.root,
                    [
                        a[at] * self.stride - self.speed * elapsed as f64 / 1000.,
                        a[at + 1],
                    ],
                );
                // During a push or takeoff, release halfway through the exposure.
                // Blend the outgoing velocity into the free arc, ending at the flight key.
                if !self.keys[j].stance[side]
                    && (k.phase == "push" || k.phase == "extend")
                    && u > 0.5
                {
                    let t = 2. * u - 1.;
                    let mix = t * t * (3. - 2. * t);
                    let b = self.keys[j].pose;
                    foot[0] += (root[0] + b[at] * self.stride - foot[0]) * mix;
                    foot[1] += (root[1] + b[at + 1] - foot[1]) * mix;
                }
            } else if self.keys[j].stance[side] {
                // Match the incoming anchor's velocity while easing into contact.
                foot[0] += self.speed * self.ms(i) as f64 / 1000. * u * u * (1. - u);
            }
            let sole = format!("{prefix}sole");
            let knee = format!("{prefix}knee");
            let goal = self
                .overrides
                .get(&id)
                .and_then(|m| m.get(&sole))
                .copied()
                .unwrap_or(foot);
            let (mid, end, e) = self.legs[side].solve(hip, goal);
            put(&knee, mid);
            put(&sole, end);
            p.error[side] = e;
            let start = plus(
                chest,
                if side == 1 {
                    [-self.shoulder[0] + 1., self.shoulder[1]]
                } else {
                    self.shoulder
                },
            );
            let angle = if side == 0 {
                z[1]
            } else if self.action == "run" {
                -40. - z[1]
            } else if self.action == "walk" {
                -z[1]
            } else {
                z[1] + 18.
            };
            let arm = &self.arms[side];
            let arc = |v: f64, r: f64| [v.to_radians().sin() * r, v.to_radians().cos() * r];
            let mid = plus(start, arc(angle, arm.lengths[0]));
            let bend = if self.action == "run" { 80. } else { 32. };
            let hand = format!("{prefix}hand");
            let target = self
                .overrides
                .get(&id)
                .and_then(|m| m.get(&hand))
                .copied()
                .unwrap_or_else(|| plus(mid, arc(angle - bend * arm.pole as f64, arm.lengths[1])));
            let (mid, end, e) = arm.solve(start, target);
            put(&format!("{prefix}elbow"), mid);
            put(&hand, end);
            p.error[2 + side] = e;
        }
        p
    }
}
#[derive(Serialize)]
struct Pose {
    index: usize,
    joints: Map<String, P>,
    error: [f64; 4],
    lift: f64,
}
impl Pose {
    fn point(&self, id: &str) -> [i32; 2] {
        grid(self.joints[id])
    }
}
fn paint(r: &Rig, p: &Pose, layer: &str, c: &mut Raster) {
    let pattern = |c: &mut Raster, x, y, rows: &[&str]| {
        c.pattern(
            x,
            y,
            &rows.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };
    let [x, y] = p.point("pelvis");
    let [u, v] = p.point("chest");
    let far = layer.starts_with("far");
    let side = if far { "far_" } else { "" };
    let point = |s: &str| p.point(&format!("{side}{s}"));
    if layer.ends_with("leg") {
        let [a, b] = point("knee");
        let [h, k] = point("sole");
        let color = if far { 2 } else { 3 };
        for (dx, dy) in [(-1, 0), (0, 0), (1, 0), (0, -1)] {
            c.line(x + dx, y + dy, a + dx, b + dy, color);
            c.line(a + dx, b + dy, h + dx, k - 1 + dy, color);
        }
        c.line(x - 1, y, a - 1, b, 1);
        c.line(a - 1, b, h - 1, k - 1, 1);
        c.put(a + 1, b, if far { 3 } else { 4 });
        pattern(c, h - 1, k - 2, &["19...", "19961", "11111"]);
    } else if layer.ends_with("arm") {
        let [a, b] = point("elbow");
        let [h, k] = point("hand");
        let [sx, sy] = grid(plus(
            p.joints["chest"],
            if far {
                [-r.shoulder[0] + 1., r.shoulder[1]]
            } else {
                r.shoulder
            },
        ));
        for dx in -1..=1 {
            let col = if dx < 0 {
                1
            } else if far {
                3
            } else {
                4
            };
            c.line(sx + dx, sy, a + dx, b, col);
            c.line(a + dx, b, h + dx, k, col);
        }
        c.put(a + 1, b, if far { 2 } else { 5 });
        pattern(c, h - 1, k, &[if far { "166" } else { "177" }, ".61"]);
    } else if layer == "coat" {
        for j in 0..=6 {
            let cx = u + (x - u) * j / 6;
            c.span(cx - 4 - j / 3, cx + 3, v + j, 1);
            c.span(cx - 3 - j / 3, cx + 2, v + j, if j < 4 { 4 } else { 3 });
        }
        c.line(u + 2, v, x - 4, y, 9);
        c.line(u + 1, v, x - 5, y, 10);
        let [hx, hy] = p.point("head");
        pattern(
            c,
            hx - 6,
            hy - 4,
            &[
                "...111111.....",
                "..13334441....",
                ".1334444551...",
                ".1333334441111",
                "..12221111111.",
                "..126677171...",
                "...166777711..",
                "...126777771..",
                "....1667771...",
                ".....16661....",
            ],
        );
        pattern(c, u - 4, v, &[".1555541", "..14431."]);
    } else {
        let [a, b] = p.point("bag");
        pattern(
            c,
            a - 4,
            b - 2,
            &[
                "..99999.", ".9bbbbb9", "9bcccbb9", "9aaa9aa9", "9abbcbb9", ".999999.",
            ],
        );
    }
}
impl State {
    fn motion_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for f in &self.frames {
            (&f.id, f.ms, f.pivot).hash(&mut h);
            for name in ORDER {
                if let Some(c) = self.cels.get(&format!("{}/{name}", f.id)) {
                    (c.offset, c.id, self.data.get(&c.data)).hash(&mut h);
                }
            }
        }
        (&self.play, &self.palette, &self.tags).hash(&mut h);
        self.layers
            .iter()
            .filter(|l| ORDER.contains(&l.id.as_str()))
            .map(|l| &l.id)
            .collect::<Vec<_>>()
            .hash(&mut h);
        h.finish()
    }
    pub(super) fn motion_edit(&mut self, f: &str, v: Value) -> Result<()> {
        if v.is_array() {
            if v[1].is_object() {
                let mut r = Rig::new(
                    v[0].as_str().unwrap(),
                    &v[1],
                    [(self.w / 2) as f64, self.h as f64 - 3.],
                )?;
                if let Some(old) = &self.studio.biped {
                    r.baked = old.baked;
                    if v[1].get("overrides").is_none() {
                        r.overrides = old.overrides.clone();
                    }
                }
                self.studio.biped = Some(r);
            } else {
                let r = self.studio.biped.as_mut().ok_or("define biped first")?;
                r.overrides.entry(f.into()).or_default().insert(
                    v[0].as_str().unwrap().into(),
                    [v[1].as_f64().unwrap(), v[2].as_f64().unwrap()],
                );
                r.check()?;
            }
            return Ok(());
        }
        let r = self.studio.biped.clone().ok_or("define biped first")?;
        let n = r.keys.len();
        if self.palette.len() < 13 || self.w * self.h * n * 6 > 4_000_000 {
            return err("need 12 colors and room for six layers");
        }
        if let Some(h) = r.baked {
            if h != self.motion_hash() || n != self.frames.len() {
                return err("manual edits or timeline conflict, bake in a fresh document");
            }
        } else {
            if self.frames.len() != 1
                || !self.cels.is_empty()
                || !self.tags.is_empty()
                || self.layers.len() != 1
                || self.frames[0].id != "f1"
            {
                return err("first bake requires a blank timeline, keep flat art as guide");
            }
            for name in &r.order {
                self.layers.push(Layer {
                    id: name.clone(),
                    locked: false,
                    visible: true,
                    opacity: 255,
                })
            }
            self.frames.resize(n, self.frames[0].clone());
        }
        if self
            .layers
            .iter()
            .any(|l| l.locked && ORDER.contains(&l.id.as_str()))
        {
            return err("generated layer locked");
        }
        let mut owned = self
            .layers
            .iter_mut()
            .filter(|l| ORDER.contains(&l.id.as_str()));
        for name in &r.order {
            owned.next().ok_or("missing generated layer")?.id = name.clone();
        }
        self.play = if r.once() { "once" } else { "loop" }.into();
        for i in 0..n {
            let id = format!("f{}", i + 1);
            self.frames[i] = Frame {
                id: id.clone(),
                ms: r.ms(i),
                pivot: grid(r.root),
            };
            let p = r.sample(r.time(i));
            for name in &r.order {
                let k = self.placement(&id, name)?;
                let d = self.cels[&k].data;
                if self.cels.values().filter(|c| c.data == d).count() > 1 {
                    return err("detach linked layers before baking");
                }
                let mut pix = vec![0; self.w * self.h];
                paint(
                    &r,
                    &p,
                    name,
                    &mut Raster {
                        mask: &[],
                        mask_origin: [0; 2],
                        w: self.w as i32,
                        pix: &mut pix,
                        clip: [0, 0, self.w as i32, self.h as i32],
                    },
                );
                if self.data[&d].as_ref() != &pix {
                    self.data.insert(d, Arc::new(pix));
                }
            }
        }
        self.tags.clear();
        self.tags.insert(
            r.action.clone(),
            ("f1".into(), format!("f{n}"), self.play.clone()),
        );
        let h = self.motion_hash();
        self.studio.biped.as_mut().unwrap().baked = Some(h);
        Ok(())
    }
    pub fn motion_report(&self, q: &Value) -> Result<Value> {
        let r = self.studio.biped.as_ref().ok_or("define biped first")?;
        if q["motion"] == "check" {
            return self.audit(r, q["speed"].as_f64().unwrap_or(r.speed));
        }
        if q["motion"] == "rig" {
            return Ok(json!(r));
        }
        Ok(json!(r.sample(q["ms"].as_u64().unwrap_or(0) as u32)))
    }
}

impl State {
    // Detect the actual lowest shoe row on the isolated leg cel, including placement.
    fn landmark(&self, f: &Frame, side: usize) -> Option<P> {
        let name = if side == 0 { "near_leg" } else { "far_leg" };
        let c = self.cels.get(&format!("{}/{name}", f.id))?;
        let data = &self.data[&c.data];
        let y = data.iter().rposition(|&i| i != 0)? / self.w;
        let x = data[y * self.w..(y + 1) * self.w]
            .iter()
            .position(|&i| i != 0)?;
        Some([
            (x as i32 + 1 + c.offset[0] - f.pivot[0]) as f64,
            (y as i32 + c.offset[1] - f.pivot[1]) as f64,
        ])
    }
    fn audit(&self, r: &Rig, speed: f64) -> Result<Value> {
        let n = r.keys.len();
        let mut warnings = vec![];
        let mut frames = vec![];
        if r.baked.is_none() {
            return Ok(
                json!({"warnings":["unbaked guide, inferred joints uncertain until placed"],"placed":r.overrides}),
            );
        }
        if self.frames.len() != n
            || self
                .frames
                .iter()
                .enumerate()
                .any(|(i, f)| f.id != format!("f{}", i + 1))
        {
            return err("timeline differs from biped");
        }
        let poses: Vec<_> = (0..n).map(|i| r.sample(r.time(i))).collect();
        let mut solver = 0f64;
        let mut raster = 0f64;
        let mut previous = None::<Vec<u8>>;
        let mut first = vec![];
        let mut changes = vec![];
        let difference = |a: &[u8], b: &[u8]| {
            a.chunks_exact(4)
                .zip(b.chunks_exact(4))
                .filter(|(x, y)| x != y)
                .count()
        };
        let mut palettes = vec![];
        for (i, f) in self.frames.iter().enumerate() {
            let p = &poses[i];
            let id = &f.id;
            let pixels = self.render(id);
            if i == 0 {
                first = pixels.clone()
            }
            let mut pal = std::collections::BTreeSet::new();
            for (k, c) in pixels.chunks_exact(4).enumerate() {
                if c[3] == 0 {
                    continue;
                }
                pal.insert([c[0], c[1], c[2], c[3]]);
                if k % self.w == 0
                    || k % self.w == self.w - 1
                    || k / self.w == 0
                    || k / self.w == self.h - 1
                {
                    warnings.push(json!([id, "edge"]));
                    break;
                }
            }
            palettes.push(pal);
            if let Some(old) = previous {
                let d = difference(&old, &pixels);
                changes.push(d);
                if d == 0 {
                    warnings.push(json!([id, "duplicate"]))
                }
            }
            previous = Some(pixels);
            let mut contacts = String::new();
            for side in 0..2 {
                let (foot, knee, label) = if side == 0 {
                    ("sole", "knee", 'N')
                } else {
                    ("far_sole", "far_knee", 'F')
                };
                let elbow = if side == 0 { "elbow" } else { "far_elbow" };
                let shoulder = plus(
                    p.joints["chest"],
                    if side == 0 {
                        r.shoulder
                    } else {
                        [-r.shoulder[0] + 1., r.shoulder[1]]
                    },
                );
                let [x, y] = shoulder;
                let [a, b] = p.joints[elbow];
                let [u, v] = p.joints[if side == 0 { "hand" } else { "far_hand" }];
                if ((a - x) * (v - y) - (b - y) * (u - x)) * (r.arms[side].pole as f64) < -0.01 {
                    warnings.push(json!([id, "joint flip", elbow]))
                }
                let [x, y] = p.joints["pelvis"];
                let [a, b] = p.joints[knee];
                let [u, v] = p.joints[foot];
                if ((a - x) * (v - y) - (b - y) * (u - x)) * (r.legs[side].pole as f64) < -0.01 {
                    warnings.push(json!([id, "joint flip", knee]))
                }
                if !r.keys[i].stance[side] {
                    continue;
                }
                contacts.push(label);
                let mut start = i;
                let mut elapsed = 0u32;
                for _ in 1..n {
                    let j = r.prev(start);
                    if j == start || !r.keys[j].stance[side] {
                        break;
                    }
                    start = j;
                    elapsed += self.frames[j].ms as u32;
                }
                if r.keys.iter().all(|k| k.stance[side]) {
                    start = 0;
                    elapsed = self.frames[..i].iter().map(|f| f.ms as u32).sum();
                }
                let world = |q: P, j: usize| plus(q, self.frames[j].pivot.map(|v| -(v as f64)));
                let advance = [speed * elapsed as f64 / 1000., 0.];
                let d = dist(
                    world(poses[start].joints[foot], start),
                    plus(world([u, v], i), advance),
                );
                solver = solver.max(d);
                if let (Some(a), Some(b)) = (
                    self.landmark(&self.frames[start], side),
                    self.landmark(f, side),
                ) {
                    let e = dist(a, plus(b, advance));
                    raster = raster.max(e);
                    if e > 1.00001 || d > 1.00001 {
                        warnings.push(json!([id, "slide", foot]))
                    }
                } else {
                    warnings.push(json!([id, "missing sole", foot]))
                }
            }
            if p.error.iter().any(|&v| v > 0.01) {
                warnings.push(json!([id, "reach", p.error]))
            }
            frames.push(json!([id, f.ms, r.keys[i].phase, contacts]));
        }
        if !r.once() && n > 1 {
            let d = difference(&first, &previous.unwrap());
            changes.sort_unstable();
            if d == 0 {
                warnings.push(json!(["f1", "duplicate endpoint"]))
            }
            if d > 2 * changes[changes.len() / 2] + 4 {
                warnings.push(json!(["f1", "abrupt seam"]))
            }
        }
        for i in 0..n {
            if n < 3 || r.once() && (i == 0 || i + 1 == n) {
                continue;
            }
            let a = r.prev(i);
            let b = (i + 1) % n;
            if palettes[i]
                .iter()
                .any(|c| !palettes[a].contains(c) && !palettes[b].contains(c))
            {
                warnings.push(json!([self.frames[i].id, "palette flicker"]))
            }
            for k in ["hand", "far_hand", "head", "sole", "far_sole"] {
                let delta = dist(poses[i].joints[k], poses[a].joints[k])
                    + dist(poses[i].joints[k], poses[b].joints[k])
                    - dist(poses[a].joints[k], poses[b].joints[k]);
                if delta > 10. {
                    warnings.push(json!([self.frames[i].id, "arc", k]))
                }
            }
        }
        if self
            .frames
            .iter()
            .enumerate()
            .any(|(i, f)| f.ms != r.ms(i) || f.pivot != grid(r.root))
        {
            warnings.push(json!(["guide timing or pivot differs"]))
        }
        if r.baked != Some(self.motion_hash()) {
            warnings.push(json!(["edited cels or timeline"]))
        }
        Ok(
            json!({"frames":frames,"speed":speed,"solver":solver,"raster":raster,"warnings":warnings}),
        )
    }
    pub fn silhouette(&self) -> Result<(Vec<u8>, Value)> {
        if self.w * self.h * self.frames.len() > 4_000_000 {
            return err("strip too large");
        }
        let mut s = self.clone();
        if s.studio.biped.is_some() {
            for l in &mut s.layers {
                if l.id == "satchel" {
                    l.visible = false
                }
            }
        }
        let w = s.w * s.frames.len();
        let mut data = vec![0; 4 * w * s.h];
        for (i, f) in s.frames.iter().enumerate() {
            for (j, p) in s.render(&f.id).chunks_exact(4).enumerate() {
                let k = 4 * (j / s.w * w + i * s.w + j % s.w);
                data[k..k + 4].copy_from_slice(&if p[3] == 0 {
                    [214, 219, 210, 255]
                } else {
                    [26, 30, 43, 255]
                });
            }
        }
        Ok((output::png(w, s.h, &data)?, json!({"frames":s.frames})))
    }
    pub fn onion(&self, f: &str) -> Vec<u8> {
        let mut data = self.render(f);
        let i = self.frames.iter().position(|v| v.id == f).unwrap();
        let n = self.frames.len();
        for (j, tint) in [
            ((i + n - 1) % n, [240, 94, 83, 100]),
            ((i + 1) % n, [66, 172, 244, 100]),
        ] {
            if self.play == "once" && i.abs_diff(j) > 1 {
                continue;
            }
            for (p, g) in data
                .chunks_exact_mut(4)
                .zip(self.render(&self.frames[j].id).chunks_exact(4))
            {
                if p[3] == 0 && g[3] != 0 {
                    p.copy_from_slice(&tint)
                }
            }
        }
        data
    }
}
impl State {
    pub fn biped_speed(&self) -> Option<f64> {
        self.studio.biped.as_ref().map(|r| r.speed)
    }
    pub fn preview_lift(&self, ms: u32) -> usize {
        self.studio
            .biped
            .as_ref()
            .map_or(0, |r| r.sample(ms).lift.round().clamp(0., 12.) as usize)
    }
}

/// Author a connected mesh's single track from joint-relative vertex offsets.
/// The bind order is the existing mesh vertex order. UVs and paint are untouched.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    layer: String,
    action: String,
    options: Value,
    vertices: Vec<(String, P)>,
    #[serde(default)]
    orient: Map<String, String>,
    origin: P,
    scale: f64,
    #[serde(default)]
    travel: bool,
    #[serde(default)]
    trajectory: bool,
}
pub(crate) fn track(shot: &mut cinema::Shot, input: &Value) -> Result<()> {
    let b: Binding = serde_json::from_value(input.clone()).map_err(|e| e.to_string())?;
    let r = Rig::new(&b.action, &b.options, [0., 0.])?;
    let mesh = shot
        .layers
        .iter_mut()
        .find(|l| l.name == b.layer)
        .and_then(|l| l.mesh.as_mut())
        .ok_or("select a mesh layer")?;
    if mesh.poses.len() != 1 || !mesh.accents.is_empty() || mesh.poses[0].2 {
        return err("protect existing mesh animation, bind a rest mesh");
    }
    if b.orient
        .iter()
        .any(|(s, t)| !JOINTS.contains(&s.as_str()) || !JOINTS.contains(&t.as_str()))
        || !(0.1..=64.).contains(&b.scale)
        || b.vertices.len() != mesh.poses[0].1.len()
        || b.vertices.len() * shot.frames as usize > 500000
        || b.vertices
            .iter()
            .any(|(s, _)| !JOINTS.contains(&s.as_str()))
    {
        return err("need one valid binding per vertex within pose budget");
    }
    let mut poses = Vec::new();
    for frame in 0..shot.frames {
        let ms = (frame * 1000 + shot.fps / 2) / shot.fps;
        let p = r.sample(ms);
        let travel = if b.travel {
            r.speed * ms as f64 / 1000.
        } else {
            0.
        };
        let lift = if b.trajectory { p.lift } else { 0. };
        let vertices = b
            .vertices
            .iter()
            .map(|(key, offset)| {
                let local = if let Some(parent) = b.orient.get(key) {
                    let [x, y] = p.joints[key];
                    let [a, b] = p.joints[parent];
                    let theta = (x - a).atan2(y - b);
                    let (s, c) = theta.sin_cos();
                    let [u, v] = *offset;
                    [u * c + v * s, v * c - u * s]
                } else {
                    *offset
                };
                let [x, y] = plus(p.joints[key], local);
                [
                    (b.origin[0] + (x - r.root[0] + travel) * b.scale) as f32,
                    (b.origin[1] + (y - r.root[1] - lift) * b.scale) as f32,
                ]
            })
            .collect();
        poses.push((frame, vertices, false))
    }
    mesh.poses = poses;
    Ok(())
}
