//! A single indexed surface with one ordered track of full vertex positions.
//! UVs belong to corners, so texture seams never split a geometric edge.
use super::*;
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub size: [u16; 2],
    pub triangles: Vec<([usize; 3], [[u16; 2]; 3])>,
    pub poses: Vec<(u32, Vec<[f32; 2]>, bool)>,
    #[serde(default)]
    pub eyelids: Vec<Stroke>,
    /// Local redraws per whole-body pose, sharing its exposure and UV space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accents: Vec<Vec<Stroke>>,
}
impl Mesh {
    pub(super) fn validate(&self, frames: u32) -> Result<u64> {
        let [w, h] = self.size;
        let Some((0, first, _)) = self.poses.first() else {
            return err("mesh needs frame zero");
        };
        let n = first.len();
        if (!self.accents.is_empty() && self.accents.len() != self.poses.len())
            || w == 0
            || h == 0
            || w > 512
            || h > 512
            || !(3..=4096).contains(&n)
            || self.triangles.is_empty()
            || self.triangles.len() > 8192
            || self.poses.windows(2).any(|p| p[0].0 >= p[1].0)
            || self.poses.iter().any(|(t, v, _)| {
                *t >= frames || v.len() != n || v.iter().flatten().any(|x| x.abs() > 8192.)
            })
        {
            return err("invalid mesh dimensions or poses");
        }
        let mut used = vec![false; n];
        let mut edges = HashMap::new();
        let mut adjacent = vec![vec![]; self.triangles.len()];
        let mut area = 0;
        for (i, (ids, uv)) in self.triangles.iter().enumerate() {
            if ids.iter().any(|&v| v >= n) || uv.iter().any(|[x, y]| *x > w || *y > h) {
                return err("mesh index or texture out of bounds");
            }
            let mut longest = 0.;
            for k in 0..3 {
                let a = ids[k];
                let b = ids[(k + 1) % 3];
                if a == b {
                    return err("collapsed mesh edge");
                }
                used[a] = true;
                if let Some(j) = edges.insert((a.min(b), a.max(b)), i) {
                    adjacent[i].push(j);
                    adjacent[j].push(i)
                }
                for (_, v, _) in &self.poses {
                    let dx = (v[a][0] - v[b][0]).abs();
                    let dy = (v[a][1] - v[b][1]).abs();
                    longest = f32::max(longest, dx.max(dy));
                }
            }
            area += (longest.ceil() as u64 + 2).pow(2);
        }
        let mut stack = vec![0];
        let mut visited = vec![false; adjacent.len()];
        while let Some(i) = stack.pop() {
            if !visited[i] {
                visited[i] = true;
                stack.extend(&adjacent[i])
            }
        }
        if used.contains(&false) || visited.contains(&false) {
            return err("mesh must be one edge-connected surface");
        }
        Ok(area * 32)
    }
    pub(super) fn draw(
        &self,
        shot: &Shot,
        layer: &Layer,
        f: u32,
        camera: [f32; 2],
        canvas: &mut Canvas,
        wire: bool,
    ) -> Result<()> {
        let i = self.poses.partition_point(|p| p.0 <= f) - 1;
        let (start, a, blink) = &self.poses[i];
        let (end, b, _) = self.poses.get(i + 1).unwrap_or(&self.poses[i]);
        let t = (f - start) as f32 / (end - start).max(1) as f32;
        let [w, h] = self.size;
        let mut atlas = Canvas {
            w: w.into(),
            h: h.into(),
            tiles: HashMap::new(),
        };
        for Stroke(k, c, p, m) in layer
            .paint
            .iter()
            .chain(self.eyelids.iter().filter(|_| *blink))
            .chain(self.accents.get(i).into_iter().flatten())
        {
            atlas.draw(
                k,
                p,
                0,
                0,
                Pixel {
                    c: shot.color(c)?,
                    z: layer.z,
                    m: *m as u8,
                },
            );
        }
        let tex = atlas.flat();
        let v: Vec<[i32; 2]> = a
            .iter()
            .zip(b)
            .map(|(p, q)| {
                std::array::from_fn(|j| {
                    (p[j] + (q[j] - p[j]) * t - camera[j] * layer.z).round() as i32
                })
            })
            .collect();
        for &(idx, uv) in &self.triangles {
            let [p, q, r] = idx.map(|k| v[k]);
            // Twice the integer pixel centre. Opposite traversals get complementary ties.
            let edge = |a: [i32; 2], b: [i32; 2], x: i32, y: i32| {
                (b[0] - a[0]) as i64 * (y - 2 * a[1]) as i64
                    - (b[1] - a[1]) as i64 * (x - 2 * a[0]) as i64
            };
            let det = edge(p, q, r[0] * 2, r[1] * 2);
            if det == 0 {
                continue;
            }
            let sign = det.signum();
            let inside =
                |d: i64, a: [i32; 2], b: [i32; 2]| d > 0 || d == 0 && ((a < b) == (sign > 0));
            for y in p[1].min(q[1]).min(r[1]).max(0)..p[1].max(q[1]).max(r[1]).min(canvas.h) {
                for x in p[0].min(q[0]).min(r[0]).max(0)..p[0].max(q[0]).max(r[0]).min(canvas.w) {
                    let weight = |a, b| sign * edge(a, b, x * 2 + 1, y * 2 + 1);
                    let u = weight(q, r);
                    let v = weight(r, p);
                    let w0 = weight(p, q);
                    if !inside(u, q, r) || !inside(v, r, p) || !inside(w0, p, q) {
                        continue;
                    }
                    let at = |j: usize| {
                        ((u * uv[0][j] as i64 + v * uv[1][j] as i64 + w0 * uv[2][j] as i64)
                            / det.abs()) as usize
                    };
                    let color =
                        tex[at(1).min(h as usize - 1) * w as usize + at(0).min(w as usize - 1)];
                    if color.c[3] != 0 {
                        canvas.span(x, x + 1, y, color)
                    }
                }
            }
        }
        if wire {
            for (ids, _) in &self.triangles {
                for j in 0..3 {
                    let [x, y] = v[ids[j]];
                    let [u, w] = v[ids[(j + 1) % 3]];
                    canvas.draw(
                        "line",
                        &[x, y, u, w],
                        0,
                        0,
                        Pixel {
                            c: [75, 244, 217, 155],
                            z: 1.,
                            m: 0,
                        },
                    );
                }
            }
        }
        Ok(())
    }
}
