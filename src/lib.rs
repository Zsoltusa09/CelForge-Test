use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap as Map,
    fs,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};
pub mod import;
pub mod output;
pub mod studio;
pub mod motion;
pub mod cinema;
pub type Result<T> = std::result::Result<T, String>;
pub fn err<T>(s: &str) -> Result<T> {
    Err(s.into())
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Frame {
    pub id: String,
    pub ms: u16,
    pub pivot: [i32; 2],
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub id: String,
    pub visible: bool,
    pub opacity: u8,
    pub locked: bool,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Cel {
    /// Logical edit group when the on-disk pixel payload was deduplicated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u64>,
    pub id: u64,
    pub data: u64,
    pub offset: [i32; 2],
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub id: String,
    pub w: usize,
    pub h: usize,
    pub palette: Vec<[u8; 4]>,
    pub colors: Map<String, u8>,
    pub layers: Vec<Layer>,
    pub frames: Vec<Frame>,
    pub cels: Map<String, Cel>,
    pub data: Map<u64, Arc<Vec<u8>>>,
    pub tags: Map<String, (String, String, String)>,
    pub play: String,
    pub next: u64,
    pub stamps: Map<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "studio::Studio::empty")]
    pub studio: studio::Studio,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub version: u8,
    pub rev: u64,
    pub state: State,
    pub changes: Vec<Value>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub observations: Map<String, (Value, Vec<u8>)>,
    keys: Map<String, (Value, Value)>,
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn ident(v: &Value) -> Result<String> {
    v.as_str()
        .filter(|s| valid_id(s))
        .map(String::from)
        .ok_or("expected an ASCII identifier".into())
}
fn number(v: &Value) -> Result<i32> {
    v.as_i64()
        .filter(|n| (-8192..=8192).contains(n))
        .map(|n| n as i32)
        .ok_or("expected integer in -8192..8192".into())
}
fn direction(s: &str) -> bool {
    matches!(s, "loop" | "once" | "pingpong")
}
fn blend(dst: &mut [u8], src: [u8; 4], opacity: u8) {
    let alpha = (src[3] as u32 * opacity as u32 + 127) / 255;
    if alpha == 0 {
        return;
    }
    let backdrop = dst[3] as u32 * (255 - alpha);
    let denominator = alpha * 255 + backdrop;
    for j in 0..3 {
        dst[j] = ((src[j] as u32 * alpha * 255 + dst[j] as u32 * backdrop + denominator / 2)
            / denominator) as u8
    }
    dst[3] = ((denominator + 127) / 255) as u8;
}
impl State {
    pub fn create(
        id: String,
        w: usize,
        h: usize,
        palette: Vec<[u8; 4]>,
        colors: Map<String, u8>,
    ) -> Result<Self> {
        let s = Self {
            id,
            w,
            h,
            palette,
            colors,
            layers: vec![Layer {
                id: "base".into(),
                visible: true,
                opacity: 255,
                locked: false,
            }],
            frames: vec![Frame {
                id: "f1".into(),
                ms: 100,
                pivot: [0, 0],
            }],
            cels: Map::new(),
            data: Map::new(),
            tags: Map::new(),
            play: "loop".into(),
            next: 1,
            stamps: Map::new(),
            studio: Default::default(),
        };
        s.validate()?;
        Ok(s)
    }
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.id)
            || !(1..=512).contains(&self.w)
            || !(1..=512).contains(&self.h)
            || self.palette.first() != Some(&[0; 4])
            || self.palette.len() > 256
            || self
                .colors
                .values()
                .any(|i| *i as usize >= self.palette.len())
            || self.frames.is_empty()
            || self.frames.len() > 128
            || self.layers.is_empty()
            || self.layers.len() > 64
            || self.data.len() * self.w * self.h > 4_000_000
            || !direction(&self.play)
        {
            return err("document limits or palette invalid");
        }
        self.validate_studio()?;
        let mut ids = std::collections::BTreeSet::new();
        for f in &self.frames {
            if !valid_id(&f.id) || f.ms == 0 || !ids.insert(&f.id) {
                return err("invalid frame");
            }
        }
        ids.clear();
        for l in &self.layers {
            if !valid_id(&l.id) || !ids.insert(&l.id) {
                return err("invalid layer");
            }
        }
        if self.stamps.len() > 1024
            || self.stamps.iter().any(|(k, r)| {
                !valid_id(k)
                    || r.is_empty()
                    || r.len() > 512
                    || r[0].is_empty()
                    || r[0].len() > 512
                    || r.iter().any(|row| {
                        row.len() != r[0].len()
                            || row.bytes().any(|b| {
                                b != b'.'
                                    && !(b as char)
                                        .to_digit(36)
                                        .is_some_and(|n| (n as usize) < self.palette.len())
                            })
                    })
            })
        {
            return err("invalid stamp library");
        }
        let mut cel_ids = std::collections::BTreeSet::new();
        if self.data.keys().any(|id| *id >= self.next)
            || self.tags.iter().any(|(k, (a, b, d))| {
                !valid_id(k)
                    || !direction(d)
                    || self
                        .frames
                        .iter()
                        .position(|f| f.id == *a)
                        .zip(self.frames.iter().position(|f| f.id == *b))
                        .is_none_or(|(a, b)| a > b)
            })
        {
            return err("invalid data IDs or tag range");
        }
        for (k, c) in &self.cels {
            if c.id >= self.next || !cel_ids.insert(c.id) {
                return err("invalid cel ID");
            }
            let (f, l) = k.split_once('/').ok_or("invalid cel key")?;
            self.target(f, l)?;
            if !self.data.contains_key(&c.data) || c.offset.iter().any(|n| n.unsigned_abs() > 8192)
            {
                return err("invalid cel placement");
            }
        }
        for d in self.data.values() {
            if d.len() != self.w * self.h || d.iter().any(|i| *i as usize >= self.palette.len()) {
                return err("invalid indexed data");
            }
        }
        Ok(())
    }
    fn target(&self, f: &str, l: &str) -> Result<()> {
        if !self.frames.iter().any(|v| v.id == f) || !self.layers.iter().any(|v| v.id == l) {
            return err("unknown frame or layer");
        }
        Ok(())
    }
    fn alloc(&mut self) -> Result<u64> {
        let id = self.next;
        self.next = id.checked_add(1).ok_or("ID limit")?;
        Ok(id)
    }
    fn placement(&mut self, f: &str, l: &str) -> Result<String> {
        self.target(f, l)?;
        let k = format!("{f}/{l}");
        if !self.cels.contains_key(&k) {
            if (self.data.len() + 1) * self.w * self.h > 4_000_000 {
                return err("pixel budget exhausted");
            }
            let id = self.alloc()?;
            self.data.insert(id, Arc::new(vec![0; self.w * self.h]));
            self.cels.insert(
                k.clone(),
                Cel {
                    group: None,
                    id,
                    data: id,
                    offset: [0, 0],
                },
            );
        }
        Ok(k)
    }
    pub fn render(&self, f: &str) -> Vec<u8> {
        let mut out = vec![0; self.w * self.h * 4];
        for l in self.layers.iter().filter(|l| l.visible) {
            let Some(c) = self.cels.get(&format!("{f}/{}", l.id)) else {
                continue;
            };
            for (n, &idx) in self.data[&c.data].iter().enumerate() {
                let x = (n % self.w) as i32 + c.offset[0];
                let y = (n / self.w) as i32 + c.offset[1];
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                if idx == 0 {
                    continue;
                }
                let s = self.palette[idx as usize];
                let off = 4 * (y as usize * self.w + x as usize);
                blend(&mut out[off..off + 4], s, l.opacity);
            }
        }
        out
    }
    /// Recompose a specified rectangle in an existing canvas. Unaffected pixels survive.
    pub fn refresh(&self, frame: &str, out: &mut [u8], rect: [usize; 4]) -> Result<()> {
        let [x, y, w, h] = rect;
        if out.len() != self.w * self.h * 4
            || x > self.w
            || y > self.h
            || w > self.w - x
            || h > self.h - y
        {
            return err("invalid dirty rectangle");
        }
        for yy in y..y + h {
            out[(yy * self.w + x) * 4..(yy * self.w + x + w) * 4].fill(0)
        }
        for layer in self.layers.iter().filter(|l| l.visible) {
            let Some(c) = self.cels.get(&format!("{frame}/{}", layer.id)) else {
                continue;
            };
            for yy in y..y + h {
                for xx in x..x + w {
                    let sx = xx as i32 - c.offset[0];
                    let sy = yy as i32 - c.offset[1];
                    if sx < 0 || sy < 0 || sx >= self.w as i32 || sy >= self.h as i32 {
                        continue;
                    }
                    let color = self.palette
                        [self.data[&c.data][sy as usize * self.w + sx as usize] as usize];
                    let off = 4 * (yy * self.w + xx);
                    blend(&mut out[off..off + 4], color, layer.opacity);
                }
            }
        }
        Ok(())
    }
    // A changed source byte can only affect the corresponding composited pixel.
    // Fall back to the full compositor for placement and palette changes.
    fn delta_region(&self, old: &Self, f: &str) -> [usize; 4] {
        let full = [0, 0, self.w, self.h];
        if self.layers != old.layers || self.palette != old.palette {
            return full;
        }
        let (mut x, mut y, mut right, mut bottom) = (self.w, self.h, 0, 0);
        for layer in self.layers.iter().filter(|l| l.visible) {
            let k = format!("{f}/{}", layer.id);
            let (a, b) = match (old.cels.get(&k), self.cels.get(&k)) {
                (Some(a), Some(b)) if a.offset == b.offset => (a, b),
                (None, None) => continue,
                _ => return full,
            };
            let (left, next) = (&old.data[&a.data], &self.data[&b.data]);
            if Arc::ptr_eq(left, next) {
                continue;
            }
            for (row, (u, v)) in left
                .chunks_exact(self.w)
                .zip(next.chunks_exact(self.w))
                .enumerate()
            {
                if u == v {
                    continue;
                }
                let py = row as i32 + b.offset[1];
                if !(0..self.h as i32).contains(&py) {
                    continue;
                }
                let start = u.iter().zip(v).position(|(a, b)| a != b).unwrap() as i32 + b.offset[0];
                let end =
                    u.iter().zip(v).rposition(|(a, b)| a != b).unwrap() as i32 + 1 + b.offset[0];
                if end <= 0 || start >= self.w as i32 {
                    continue;
                }
                x = x.min(start.max(0) as usize);
                right = right.max((end as usize).min(self.w));
                y = y.min(py as usize);
                bottom = bottom.max(py as usize + 1);
            }
        }
        if right == 0 {
            return [0; 4];
        }
        [x, y, right - x, bottom - y]
    }
    fn same_placements(&self, prev: &Self, frame: &str) -> bool {
        self.palette == prev.palette
            && self.layers == prev.layers
            && self.layers.iter().all(|l| {
                let k = format!("{frame}/{}", l.id);
                match (self.cels.get(&k), prev.cels.get(&k)) {
                    (Some(a), Some(b)) => {
                        a == b && Arc::ptr_eq(&self.data[&a.data], &prev.data[&b.data])
                    }
                    (None, None) => true,
                    _ => false,
                }
            })
    }
    pub fn sequence(&self) -> Vec<usize> {
        let mut v: Vec<_> = (0..self.frames.len()).collect();
        if self.play == "pingpong" && v.len() > 2 {
            v.extend((1..self.frames.len() - 1).rev())
        }
        v
    }
    pub fn seek(&self, ms: u128) -> usize {
        let seq = self.sequence();
        let total: u128 = seq.iter().map(|&i| self.frames[i].ms as u128).sum();
        let mut t = if self.play == "once" {
            ms.min(total - 1)
        } else {
            ms % total
        };
        for i in seq {
            let d = self.frames[i].ms as u128;
            if t < d {
                return i;
            }
            t -= d
        }
        0
    }
    fn color(&self, v: &Value) -> Result<u8> {
        v.as_u64()
            .filter(|n| *n < (self.palette.len() as u64))
            .map(|n| n as u8)
            .or_else(|| self.colors.get(v.as_str()?).copied())
            .ok_or("unknown palette index or color name".into())
    }
}
#[derive(Debug)]
pub enum Op {
    Studio(studio::Command),
    Translate(i32, i32),
    Repeat(String, i32, i32, i32, i32, i32),
    Mask(Vec<String>),
    Copy(String, i32, i32, i32, i32),
    Scale(i32),
    Reorder(Vec<usize>),
    Layer(String),
    Frame(String, u16),
    Duplicate(String, String, bool),
    Link(String),
    Detach,
    Duration(u16),
    Pivot(i32, i32),
    Offset(i32, i32),
    Mode(String),
    Tag(String, String, String, String),
    Opacity(u8),
    Visible(bool),
    Lock(bool),
    Order(usize),
    Paint(String, Vec<i32>, u8),
    Pattern(i32, i32, Vec<String>),
    Define(String, Vec<String>),
    Stamp(String, i32, i32),
    Flip(bool),
    Rotate,
    Remap(u8, u8),
    Select(i32, i32, i32, i32),
}
impl Op {
    fn parse(s: &State, v: &Value) -> Result<Self> {
        let a = v.as_array().ok_or("expected operation array")?;
        let verb = a.first().and_then(Value::as_str).ok_or("missing verb")?;
        let a = &a[1..];
        let id = ident;
        let n = number;
        let dur = |v: &Value| {
            v.as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or("duration must be 1..65535 ms")
        };
        let rows = |v: &Value| -> Result<Vec<String>> {
            let r: Vec<String> = serde_json::from_value(v.clone()).map_err(|_| "expected rows")?;
            if r.is_empty()
                || r.len() > 512
                || r[0].is_empty()
                || r[0].len() > 512
                || r.iter().any(|x| {
                    x.len() != r[0].len()
                        || !x.bytes().all(|b| {
                            b == b'.'
                                || (b as char)
                                    .to_digit(36)
                                    .is_some_and(|i| i < s.palette.len() as u32)
                        })
                })
            {
                return err("invalid pattern width or symbols");
            }
            Ok(r)
        };
        if let Some(c) = studio::Command::parse(s, verb, a)? {
            return Ok(Self::Studio(c));
        }
        Ok(match (verb, a) {
            ("repeat", [key, x, y, count, dx, dy]) if (1..=512).contains(&n(count)?) => {
                Self::Repeat(id(key)?, n(x)?, n(y)?, n(count)?, n(dx)?, n(dy)?)
            }
            ("copy", [k, x, y, w, h]) => Self::Copy(id(k)?, n(x)?, n(y)?, n(w)?, n(h)?),
            ("scale", [k]) if (1..=16).contains(&n(k)?) => Self::Scale(n(k)?),
            ("palette_order", [order]) => Self::Reorder(
                serde_json::from_value(order.clone())
                    .map_err(|_| "expected old indices in new order")?,
            ),
            ("layer", [l]) => Self::Layer(id(l)?),
            ("frame", [f, d]) => Self::Frame(id(f)?, dur(d)?),
            ("duplicate" | "linked", [to, from]) => {
                Self::Duplicate(id(to)?, id(from)?, verb == "linked")
            }
            ("link", [from]) => Self::Link(id(from)?),
            ("detach", []) => Self::Detach,
            ("duration", [d]) => Self::Duration(dur(d)?),
            ("pivot", [x, y]) => Self::Pivot(n(x)?, n(y)?),
            ("translate", [x, y]) => Self::Translate(n(x)?, n(y)?),
            ("offset", [x, y]) => Self::Offset(n(x)?, n(y)?),
            ("play", [m]) if direction(m.as_str().unwrap_or("")) => Self::Mode(id(m)?),
            ("tag", [k, f, t, d]) if direction(d.as_str().unwrap_or("")) => {
                Self::Tag(id(k)?, id(f)?, id(t)?, id(d)?)
            }
            ("opacity", [o]) => Self::Opacity(n(o)?.try_into().map_err(|_| "opacity 0..255")?),
            ("visible" | "lock", [v]) => {
                let b = v.as_bool().ok_or("expected boolean")?;
                if verb == "lock" {
                    Self::Lock(b)
                } else {
                    Self::Visible(b)
                }
            }
            ("order", [i]) => Self::Order(n(i)? as usize),
            ("pattern", [x, y, r]) => Self::Pattern(n(x)?, n(y)?, rows(r)?),
            ("define", [k, r]) => Self::Define(id(k)?, rows(r)?),
            ("stamp", [k, x, y]) => Self::Stamp(id(k)?, n(x)?, n(y)?),
            ("flip", [axis]) if axis == "x" || axis == "y" => Self::Flip(axis == "x"),
            ("rotate", []) => Self::Rotate,
            ("remap", [a, b]) => Self::Remap(s.color(a)?, s.color(b)?),
            ("mask", [v]) => {
                let rows = rows(v)?;
                if rows
                    .iter()
                    .any(|r| !r.bytes().all(|b| b == b'1' || b == b'.'))
                {
                    return err("mask accepts 1 and .");
                }
                Self::Mask(rows)
            }
            ("select", [x, y, w, h]) => Self::Select(n(x)?, n(y)?, n(w)?, n(h)?),
            (
                "pixel" | "fill" | "line" | "polyline" | "rect" | "box" | "ellipse" | "oval"
                | "polygon" | "outline",
                args,
            ) if args.len() >= 3 => {
                let (c, coords) = args.split_last().unwrap();
                let p = coords.iter().map(n).collect::<Result<Vec<_>>>()?;
                let valid = match verb {
                    "pixel" | "fill" => p.len() == 2,
                    "polygon" | "outline" => p.len() >= 6 && p.len() % 2 == 0,
                    "polyline" => p.len() >= 4 && p.len() % 2 == 0,
                    _ => p.len() == 4,
                };
                if !valid || p.len() > 256 {
                    return err("wrong coordinate count");
                }
                Self::Paint(verb.into(), p, s.color(c)?)
            }
            _ => return err("unknown verb or wrong arguments; inspect help"),
        })
    }
}
#[derive(Clone, Default)]
pub struct History {
    undo: Vec<State>,
    redo: Vec<State>,
}
impl Project {
    pub fn new(state: State) -> Self {
        Self {
            version: 1,
            rev: 0,
            state,
            changes: vec![],
            observations: Map::new(),
            keys: Map::new(),
        }
    }
    pub fn apply(&mut self, q: &Value, h: &mut History) -> Result<Value> {
        if q["doc"].as_str() != Some(&self.state.id) {
            return err("unknown document");
        }
        let key = q["key"].as_str();
        if let Some((old, r)) = key.and_then(|k| self.keys.get(k)) {
            return if old == q {
                Ok(r.clone())
            } else {
                err("idempotency key reused; choose a fresh key")
            };
        }
        if key.is_some() && self.keys.len() >= 4096 {
            return err("idempotency cache full");
        }
        if q["base"].as_u64() != Some(self.rev) {
            return err("stale revision; inspect changes and rebase");
        }
        let mut s = self.state.clone();
        let f = q["target"]["frame"].as_str().unwrap_or("f1");
        let l = q["target"]["layer"].as_str().unwrap_or("base");
        let mut sel;
        let ops = q["ops"].as_array().ok_or("missing ops")?;
        if ops.len() > 2048 {
            return err("batch exceeds 2048 operations");
        }
        let targets = if let Some(range) = q["target"]["range"].as_array() {
            if range.len() != 2 {
                return err("range needs two frame IDs");
            }
            let pos = |v: &Value| {
                s.frames
                    .iter()
                    .position(|f| Some(f.id.as_str()) == v.as_str())
                    .ok_or("unknown range endpoint")
            };
            let (a, b) = (pos(&range[0])?, pos(&range[1])?);
            if a > b {
                return err("reversed range");
            }
            s.frames[a..=b]
                .iter()
                .map(|f| f.id.clone())
                .collect::<Vec<_>>()
        } else {
            vec![f.to_string()]
        };
        if targets.len() * ops.len() > 4096 {
            return err("expanded batch exceeds 4096 operations");
        }
        let mut visited = std::collections::BTreeSet::new();
        let mut work = 0usize;
        let mut expanded = ops.len() * targets.len();
        for first in targets {
            let mut f = first;
            let mut l = l;
            let mut mask: Vec<String> = Vec::new();
            sel = [0, 0, s.w as i32, s.h as i32];
            for (i, v) in ops.iter().enumerate() {
                Op::parse(&s, v)
                    .and_then(|op| {
                        if let Op::Studio(studio::Command::At(ref frame, ref layer)) = op {
                            if q["target"].get("range").is_some() {
                                return err("at cannot switch a range");
                            }
                            s.target(frame, layer)?;
                            f = frame.clone();
                            l = v[2].as_str().unwrap();
                            sel = [0, 0, s.w as i32, s.h as i32];
                            mask.clear();
                            return Ok(());
                        }
                        if let Op::Studio(studio::Command::Use(ref key)) = op {
                            if q["target"].get("range").is_some() {
                                return err("use a clip on one target");
                            }
                            let list = s.studio.clips.get(key).ok_or("unknown clip")?.clone();
                            expanded += list.len();
                            if expanded > 4096 {
                                return err("expanded clip limit");
                            }
                            for op in list {
                                let sub = Op::parse(&s, &op)?;
                                if let Op::Studio(ref c) = sub {
                                    work += c.cost(&s);
                                    if work > 64_000_000 {
                                        return err("studio work limit");
                                    }
                                }
                                s.run(&f, l, sub, &mut sel, &mut mask)?;
                            }
                            return Ok(());
                        }
                        if let Op::Studio(ref command) = op {
                            work += command.cost(&s);
                            if work > 64_000_000 {
                                return err("studio work limit, split the batch");
                            }
                            if q["target"].get("range").is_some()
                                && !matches!(
                                    command,
                                    studio::Command::Brush(..)
                                        | studio::Command::Scatter(..)
                                        | studio::Command::Anchor(..)
                                )
                            {
                                return err("global command cannot target range");
                            }
                        }
                        let raster = matches!(
                            op,
                            Op::Paint(..)
                                | Op::Scale(..)
                                | Op::Rotate
                                | Op::Flip(..)
                                | Op::Remap(..)
                                | Op::Stamp(..)
                                | Op::Repeat(..)
                                | Op::Pattern(..)
                        );
                        if raster
                            || matches!(
                                op,
                                Op::Studio(
                                    studio::Command::Brush(..) | studio::Command::Scatter(..)
                                )
                            )
                        {
                            if let Some(c) = s.cels.get(&format!("{f}/{l}")) {
                                if !visited.insert((i, c.data)) {
                                    return Ok(());
                                }
                            }
                        }
                        s.run(&f, l, op, &mut sel, &mut mask)
                    })
                    .map_err(|e| format!("op {i}: {e}; inspect help or target IDs"))?
            }
        }
        // A detached placement or link can orphan a logical payload.
        let live: std::collections::BTreeSet<_> = s.cels.values().map(|cel| cel.data).collect();
        s.data.retain(|id, _| live.contains(id));
        s.validate()?;
        let (mut result, prev) = self.commit(s);
        if result["changed"] == true {
            result["target"] = q["target"].clone();
            result["verbs"] = json!(ops
                .iter()
                .filter_map(|op| op[0].as_str())
                .collect::<std::collections::BTreeSet<_>>());
            if let Some(last) = self.changes.last_mut() {
                *last = result.clone()
            }
        }
        if result["changed"] == true {
            h.undo.push(prev);
            if h.undo.len() > 32 {
                h.undo.remove(0);
            }
            h.redo.clear();
        }
        if let Some(k) = key {
            if self.keys.len() < 4096 {
                self.keys.insert(k.into(), (q.clone(), result.clone()));
            }
        }
        Ok(result)
    }
    fn commit(&mut self, s: State) -> (Value, State) {
        let changed = self.state != s;
        let mut per_frame = Map::new();
        let mut frames = vec![];
        let mut bounds = [s.w as i32, s.h as i32, -1, -1];
        for f in &s.frames {
            if s.same_placements(&self.state, &f.id) && self.state.frames.contains(f) {
                continue;
            }
            let mut local = [s.w as i32, s.h as i32, -1, -1];
            let region = s.delta_region(&self.state, &f.id);
            let [rx, ry, rw, rh] = region;
            let (a, b) = if rw == 0 {
                (vec![], vec![])
            } else if rw * rh < s.w * s.h / 2 {
                let mut a = vec![0; s.w * s.h * 4];
                let mut b = a.clone();
                self.state.refresh(&f.id, &mut a, region).unwrap();
                s.refresh(&f.id, &mut b, region).unwrap();
                (a, b)
            } else {
                (self.state.render(&f.id), s.render(&f.id))
            };
            let mut touched = false;
            for yy in ry..ry + rh {
                for xx in rx..rx + rw {
                    let i = yy * s.w + xx;
                    if a[4 * i..4 * i + 4] != b[4 * i..4 * i + 4] {
                        let x = (i % s.w) as i32;
                        let y = (i / s.w) as i32;
                        local = [
                            local[0].min(x),
                            local[1].min(y),
                            local[2].max(x),
                            local[3].max(y),
                        ];
                        bounds = [
                            bounds[0].min(x),
                            bounds[1].min(y),
                            bounds[2].max(x),
                            bounds[3].max(y),
                        ];
                        touched = true
                    }
                }
            }
            if touched {
                per_frame.insert(
                    &f.id,
                    [
                        local[0],
                        local[1],
                        local[2] - local[0] + 1,
                        local[3] - local[1] + 1,
                    ],
                );
            }
            if touched
                || !self.state.frames.contains(f)
                || !s.same_placements(&self.state, &f.id) && changed
            {
                frames.push(f.id.clone())
            }
        }
        let per_frame = json!(per_frame);
        let previous = std::mem::replace(&mut self.state, s);
        if changed {
            self.rev += 1
        }
        let dirty = if bounds[2] >= 0 {
            json!([
                bounds[0],
                bounds[1],
                bounds[2] - bounds[0] + 1,
                bounds[3] - bounds[1] + 1
            ])
        } else {
            Value::Null
        };
        let r = json!({"rev":self.rev,"frames":frames,"dirty":dirty,"frame_dirty":per_frame,"changed":changed});
        if changed {
            self.changes.push(r.clone())
        }
        (r, previous)
    }
    pub fn history(&mut self, undo: bool, h: &mut History) -> Result<Value> {
        let (from, to) = if undo {
            (&mut h.undo, &mut h.redo)
        } else {
            (&mut h.redo, &mut h.undo)
        };
        let mut s = from.pop().ok_or("history empty")?;
        s.next = s.next.max(self.state.next);
        let (r, prev) = self.commit(s);
        to.push(prev);
        Ok(r)
    }
    pub fn load(path: &Path) -> Result<Self> {
        let f = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        f.take(32_000_001)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if buf.len() > 32_000_000 {
            return err("project too large");
        }
        let mut p: Self = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
        if !matches!(p.version, 1 | 2) {
            return err("unsupported project version");
        }
        let mut logical = Map::new();
        for c in p.state.cels.values_mut() {
            let bytes = p.state.data.get(&c.data).ok_or("unknown payload")?.clone();
            let id = c.group.take().unwrap_or(c.data);
            if let Some(old) = logical.insert(id, bytes.clone()) {
                if old != bytes {
                    return err("conflicting link group");
                }
            }
            c.data = id;
        }
        p.state.data = logical;
        p.state.validate()?;
        Ok(p)
    }
    pub fn save(&self, path: &Path, expected: Option<u64>) -> Result<()> {
        use fs2::FileExt;
        let sibling = |suffix: &str| {
            let mut p = path.as_os_str().to_os_string();
            p.push(suffix);
            std::path::PathBuf::from(p)
        };
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(sibling(".lockfile"))
            .map_err(|e| e.to_string())?;
        lock.lock_exclusive().map_err(|e| e.to_string())?;
        if path.exists() {
            let old = Self::load(path)?;
            if expected != Some(old.rev) || old.state.id != self.state.id {
                return err("stale on disk; reopen");
            }
        }
        let mut wire = self.clone();
        if !wire.state.studio.empty() {
            wire.version = 2;
        }
        let mut canonical = Map::<&[u8], u64>::new();
        let mut physical = Map::new();
        for (&id, pixels) in &self.state.data {
            let shared = *canonical.entry(pixels.as_slice()).or_insert(id);
            physical.insert(id, shared);
        }
        for c in wire.state.cels.values_mut() {
            let id = physical[&c.data];
            if id != c.data {
                c.group = Some(c.data);
                c.data = id
            }
        }
        wire.state.data.retain(|id, _| physical[id] == *id);
        let bytes = serde_json::to_vec(&wire).map_err(|e| e.to_string())?;
        if bytes.len() > 32_000_000 {
            return err("project too large");
        }
        let tmp = sibling(&format!(
            ".{}.{}.writing",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let result = f.write_all(&bytes).and_then(|_| f.sync_all());
        drop(f);
        let result = result.and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result.map_err(|e| e.to_string())
    }
}
impl State {
    fn run(
        &mut self,
        f: &str,
        l: &str,
        op: Op,
        sel: &mut [i32; 4],
        mask: &mut Vec<String>,
    ) -> Result<()> {
        use Op::*;
        self.target(f, l)?;
        let fi = self.frames.iter().position(|v| v.id == f).unwrap();
        let li = self.layers.iter().position(|v| v.id == l).unwrap();
        match op {
            Studio(cmd) => self.studio_run(f, l, cmd, sel, mask)?,
            Reorder(order) => {
                if !self.studio.clips.is_empty() {
                    return err("palette order would invalidate stored clip indices");
                }
                let mut perm = order.clone();
                perm.sort_unstable();
                if order.first() != Some(&0) || perm != (0..self.palette.len()).collect::<Vec<_>>()
                {
                    return err("expected a permutation with transparent index first");
                }
                let mut inv = [0u8; 256];
                for (i, &old) in order.iter().enumerate() {
                    inv[old] = i as u8
                }
                let palette = self.palette.clone();
                self.palette = order.iter().map(|&i| palette[i]).collect();
                for idx in self.colors.values_mut() {
                    *idx = inv[*idx as usize]
                }
                for data in self.data.values_mut() {
                    for idx in Arc::make_mut(data) {
                        *idx = inv[*idx as usize]
                    }
                }
                for rows in self.stamps.values_mut() {
                    for row in rows {
                        let mut next = String::new();
                        for c in row.chars() {
                            next.push(if let Some(k) = c.to_digit(36) {
                                char::from_digit(inv[k as usize] as u32, 36)
                                    .ok_or("reordered stamp exceeds base36")?
                            } else {
                                c
                            })
                        }
                        *row = next
                    }
                }
            }
            Layer(id) => {
                if self.layers.iter().any(|v| v.id == id) || self.layers.len() >= 64 {
                    return err("duplicate or excess layer");
                }
                self.layers.push(crate::Layer {
                    id,
                    visible: true,
                    opacity: 255,
                    locked: false,
                })
            }
            Frame(id, ms) => {
                if self.frames.iter().any(|v| v.id == id) || self.frames.len() >= 128 {
                    return err("duplicate or excess frame");
                }
                self.frames.push(crate::Frame {
                    id,
                    ms,
                    pivot: [0, 0],
                })
            }
            Duplicate(to, from, linked) => {
                self.target(&from, l)?;
                if self.frames.iter().any(|v| v.id == to) || self.frames.len() >= 128 {
                    return err("duplicate or excess frame");
                }
                if !linked
                    && (self.data.len()
                        + self
                            .layers
                            .iter()
                            .filter(|l| self.cels.contains_key(&format!("{from}/{}", l.id)))
                            .count())
                        * self.w
                        * self.h
                        > 4_000_000
                {
                    return err("duplicate exceeds document pixel budget");
                }
                let mut frame = self.frames.iter().find(|v| v.id == from).unwrap().clone();
                frame.id = to.clone();
                self.frames.push(frame);
                for layer in self.layers.clone() {
                    if let Some(mut c) = self.cels.get(&format!("{from}/{}", layer.id)).cloned() {
                        c.id = self.alloc()?;
                        if !linked {
                            let id = self.alloc()?;
                            self.data.insert(id, self.data[&c.data].clone());
                            c.data = id
                        }
                        self.cels.insert(format!("{to}/{}", layer.id), c);
                    }
                }
            }
            Duration(ms) => self.frames[fi].ms = ms,
            Pivot(x, y) => self.frames[fi].pivot = [x, y],
            Mode(m) => self.play = m,
            Tag(k, a, b, d) => {
                self.target(&a, l)?;
                self.target(&b, l)?;
                self.tags.insert(k, (a, b, d));
            }
            Opacity(a) => self.layers[li].opacity = a,
            Visible(v) => self.layers[li].visible = v,
            Lock(v) => self.layers[li].locked = v,
            Order(i) => {
                if i >= self.layers.len() {
                    return err("layer order out of bounds");
                }
                let layer = self.layers.remove(li);
                self.layers.insert(i, layer)
            }
            Select(x, y, w, h) => {
                *sel = [x, y, w, h];
                mask.clear()
            }
            Mask(rows) => *mask = rows,
            Define(k, r) => {
                self.stamps.insert(k, r);
            }
            op => {
                if self.layers[li].locked {
                    return err("layer locked");
                }
                let k = self.placement(f, l)?;
                let c = self.cels[&k].clone();
                match op {
                    Link(from) => {
                        let other = self.placement(&from, l)?;
                        self.cels.get_mut(&k).unwrap().data = self.cels[&other].data;
                    }
                    Detach => {
                        let id = self.alloc()?;
                        self.data.insert(id, self.data[&c.data].clone());
                        self.cels.get_mut(&k).unwrap().data = id
                    }
                    Translate(dx, dy) => {
                        self.cels.get_mut(&k).unwrap().offset = [c.offset[0] + dx, c.offset[1] + dy]
                    }
                    Offset(x, y) => self.cels.get_mut(&k).unwrap().offset = [x, y],
                    op => {
                        let w = self.w as i32;
                        let h = self.h as i32;
                        let pix = Arc::make_mut(self.data.get_mut(&c.data).unwrap());
                        let [ox, oy] = c.offset;
                        let mut r = Raster {
                            mask,
                            mask_origin: [sel[0] - ox, sel[1] - oy],
                            w,
                            pix,
                            clip: [
                                (sel[0] - ox).max(0),
                                (sel[1] - oy).max(0),
                                (sel[0] + sel[2] - ox).min(w),
                                (sel[1] + sel[3] - oy).min(h),
                            ],
                        };
                        match op {
                            Repeat(key, x, y, count, dx, dy) => {
                                let rows = self.stamps.get(&key).ok_or("unknown stamp")?;
                                if count as usize * rows.len() * rows[0].len() > 4_000_000 {
                                    return err("expanded stamp exceeds limit");
                                }
                                for i in 0..count {
                                    r.pattern(x - ox + i * dx, y - oy + i * dy, rows)
                                }
                            }
                            Copy(key, x, y, w, h) => {
                                if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
                                    return err("invalid copy dimensions");
                                }
                                let mut rows = Vec::new();
                                for j in 0..h {
                                    let mut row = String::new();
                                    for i in 0..w {
                                        let (px, py) = (x + i - ox, y + j - oy);
                                        row.push(if r.inside(px, py) {
                                            char::from_digit(r.at(px, py) as u32, 36)
                                                .ok_or("stamp exceeds base36")?
                                        } else {
                                            '.'
                                        })
                                    }
                                    rows.push(row)
                                }
                                self.stamps.insert(key, rows);
                            }
                            Scale(factor) => {
                                let old = r.pix.clone();
                                for y in r.clip[1]..r.clip[3] {
                                    for x in r.clip[0]..r.clip[2] {
                                        r.put(x, y, old[((y / factor) * w + x / factor) as usize])
                                    }
                                }
                            }
                            Paint(kind, mut p, col) => {
                                for (i, xy) in p.chunks_exact_mut(2).enumerate() {
                                    if i == 0
                                        || !matches!(
                                            kind.as_str(),
                                            "rect" | "box" | "ellipse" | "oval"
                                        )
                                    {
                                        xy[0] -= ox;
                                        xy[1] -= oy
                                    }
                                }
                                r.paint(&kind, &p, col)
                            }
                            Pattern(x, y, rows) => r.pattern(x - ox, y - oy, &rows),
                            Stamp(key, x, y) => r.pattern(
                                x - ox,
                                y - oy,
                                self.stamps.get(&key).ok_or("unknown stamp")?,
                            ),
                            Remap(a, b) => {
                                for y in r.clip[1]..r.clip[3] {
                                    for x in r.clip[0]..r.clip[2] {
                                        if r.at(x, y) == a {
                                            r.put(x, y, b)
                                        }
                                    }
                                }
                            }
                            Flip(_) | Rotate => {
                                let old = r.pix.clone();
                                for y in r.clip[1]..r.clip[3] {
                                    for x in r.clip[0]..r.clip[2] {
                                        let (sx, sy) = match op {
                                            Flip(true) => (w - 1 - x, y),
                                            Flip(false) => (x, h - 1 - y),
                                            _ => (y, h - 1 - x),
                                        };
                                        r.put(
                                            x,
                                            y,
                                            if sx >= 0 && sy >= 0 && sx < w && sy < h {
                                                old[(sy * w + sx) as usize]
                                            } else {
                                                0
                                            },
                                        )
                                    }
                                }
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                self.data
                    .retain(|id, _| self.cels.values().any(|c| c.data == *id));
            }
        }
        Ok(())
    }
}
struct Raster<'a> {
    mask: &'a [String],
    mask_origin: [i32; 2],
    w: i32,
    pix: &'a mut Vec<u8>,
    clip: [i32; 4],
}
impl Raster<'_> {
    fn inside(&self, x: i32, y: i32) -> bool {
        x >= self.clip[0]
            && y >= self.clip[1]
            && x < self.clip[2]
            && y < self.clip[3]
            && (self.mask.is_empty()
                || self
                    .mask
                    .get((y - self.mask_origin[1]) as usize)
                    .and_then(|r| r.as_bytes().get((x - self.mask_origin[0]) as usize))
                    == Some(&b'1'))
    }
    fn at(&self, x: i32, y: i32) -> u8 {
        self.pix[(y * self.w + x) as usize]
    }
    fn put(&mut self, x: i32, y: i32, c: u8) {
        if self.inside(x, y) {
            self.pix[(y * self.w + x) as usize] = c
        }
    }
    fn span(&mut self, x: i32, end: i32, y: i32, c: u8) {
        let x = x.max(self.clip[0]);
        let end = end.min(self.clip[2]);
        if !self.mask.is_empty() {
            for xx in x..end {
                self.put(xx, y, c)
            }
            return;
        }
        if y >= self.clip[1] && y < self.clip[3] && x < end {
            self.pix[(y * self.w + x) as usize..(y * self.w + end) as usize].fill(c)
        }
    }
    fn pattern(&mut self, x: i32, y: i32, rows: &[String]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, b) in row.chars().enumerate() {
                if let Some(c) = b.to_digit(36) {
                    self.put(x + i as i32, y + j as i32, c as u8)
                }
            }
        }
    }
    fn line(&mut self, mut x: i32, mut y: i32, tx: i32, ty: i32, c: u8) {
        let dx = (tx - x).abs();
        let dy = -(ty - y).abs();
        let sx = (tx - x).signum();
        let sy = (ty - y).signum();
        let mut e = dx + dy;
        loop {
            self.put(x, y, c);
            if x == tx && y == ty {
                break;
            }
            let twice = 2 * e;
            if twice >= dy {
                e += dy;
                x += sx
            }
            if twice <= dx {
                e += dx;
                y += sy
            }
        }
    }
    fn flood(&mut self, x: i32, y: i32, c: u8) {
        if !self.inside(x, y) || self.at(x, y) == c {
            return;
        }
        let old = self.at(x, y);
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if self.at(x, y) != old {
                continue;
            }
            let mut a = x;
            let mut b = x + 1;
            while self.inside(a - 1, y) && self.at(a - 1, y) == old {
                a -= 1
            }
            while self.inside(b, y) && self.at(b, y) == old {
                b += 1
            }
            self.span(a, b, y, c);
            for ny in [y - 1, y + 1] {
                let mut active = false;
                for xx in a..b {
                    let same = self.inside(xx, ny) && self.at(xx, ny) == old;
                    if same && !active {
                        stack.push((xx, ny))
                    }
                    active = same
                }
            }
        }
    }
    fn paint(&mut self, kind: &str, p: &[i32], c: u8) {
        let (x, y) = (p[0], p[1]);
        match kind {
            "pixel" => self.put(x, y, c),
            "fill" => self.flood(x, y, c),
            "line" | "polyline" | "outline" => {
                for edge in p.windows(4).step_by(2) {
                    self.line(edge[0], edge[1], edge[2], edge[3], c)
                }
                if kind == "outline" {
                    self.line(p[p.len() - 2], p[p.len() - 1], x, y, c)
                }
            }
            "rect" | "box" => {
                let (w, h) = (p[2], p[3]);
                for yy in y.max(self.clip[1])..(y + h).min(self.clip[3]) {
                    if kind == "rect" || yy == y || yy == y + h - 1 {
                        self.span(x, x + w, yy, c)
                    } else if w > 0 {
                        self.put(x, yy, c);
                        self.put(x + w - 1, yy, c)
                    }
                }
            }
            "ellipse" | "oval" => {
                // Midpoint ellipse in a bounding rectangle; mirror each boundary sample.
                let (w, h) = (p[2], p[3]);
                if w <= 0 || h <= 0 {
                    return;
                }
                if w == 1 || h == 1 {
                    self.line(x, y, x + w - 1, y + h - 1, c);
                    return;
                }
                let (mut left, mut right) = (x, x + w - 1);
                let (a, b) = ((w - 1) as i64, (h - 1) as i64);
                let (mut bottom, mut top) = (y + h / 2, y + (h - 1) / 2);
                let mut dx = 4 * (1 - a) * b * b;
                let mut dy = 4 * ((b & 1) + 1) * a * a;
                let mut e = dx + dy + (b & 1) * a * a;
                let mut row = |l: i32, r: i32, yy: i32| {
                    if kind == "ellipse" {
                        self.span(l, r + 1, yy, c)
                    } else {
                        self.put(l, yy, c);
                        self.put(r, yy, c)
                    }
                };
                while left <= right {
                    row(left, right, top);
                    row(left, right, bottom);
                    let twice = e * 2;
                    if twice <= dy {
                        bottom += 1;
                        top -= 1;
                        dy += 8 * a * a;
                        e += dy
                    }
                    if twice >= dx || 2 * e > dy {
                        left += 1;
                        right -= 1;
                        dx += 8 * b * b;
                        e += dx
                    }
                }
                while bottom - top < h - 1 {
                    row(left - 1, right + 1, top);
                    row(left - 1, right + 1, bottom);
                    bottom += 1;
                    top -= 1
                }
            }
            "polygon" => {
                let mut edges = Vec::with_capacity(p.len() / 2);
                for yy in self.clip[1]..self.clip[3] {
                    edges.clear();
                    for i in (0..p.len()).step_by(2) {
                        let j = (i + 2) % p.len();
                        let (mut a, mut b) = ((p[i], p[i + 1]), (p[j], p[j + 1]));
                        if a.1 > b.1 {
                            std::mem::swap(&mut a, &mut b)
                        }
                        if yy >= a.1 && yy < b.1 {
                            let dy = (b.1 - a.1) as i64;
                            let num = 2 * a.0 as i64 * dy
                                + (2 * (yy - a.1) + 1) as i64 * (b.0 - a.0) as i64
                                - dy;
                            edges.push((-(-num).div_euclid(2 * dy)) as i32)
                        }
                    }
                    edges.sort_unstable();
                    for pair in edges.chunks_exact(2) {
                        self.span(pair[0], pair[1], yy, c)
                    }
                }
            }
            _ => unreachable!(),
        }
    }
}
