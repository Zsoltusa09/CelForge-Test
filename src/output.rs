use super::*;
use std::io::BufWriter;
pub fn png(w: usize, h: usize, bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![];
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(bytes).map_err(|e| e.to_string())?;
    }
    Ok(out)
}
pub fn crop(s: &State, bytes: &[u8], rect: [usize; 4], scale: usize) -> Result<Vec<u8>> {
    let [x, y, w, h] = rect;
    if w == 0
        || h == 0
        || x > s.w
        || y > s.h
        || w > s.w - x
        || h > s.h - y
        || !(1..=16).contains(&scale)
        || w * h * scale * scale > 4_000_000
    {
        return err("invalid crop or scale");
    }
    let mut data = Vec::with_capacity(w * h * scale * scale * 4);
    for j in 0..h * scale {
        for i in 0..w * scale {
            let k = 4 * ((y + j / scale) * s.w + x + i / scale);
            data.extend_from_slice(&bytes[k..k + 4])
        }
    }
    png(w * scale, h * scale, &data)
}
fn render_all(s: &State) -> Vec<Vec<u8>> {
    let n = s.frames.len();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    if n * s.w * s.h < 200_000 || threads == 1 {
        return s.frames.iter().map(|f| s.render(&f.id)).collect();
    }
    std::thread::scope(|scope| {
        let workers: Vec<_> = s
            .frames
            .chunks(n.div_ceil(threads))
            .map(|chunk| {
                scope.spawn(move || chunk.iter().map(|f| s.render(&f.id)).collect::<Vec<_>>())
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}
pub fn sheet(s: &State, trim: bool) -> Result<(Vec<u8>, Value)> {
    sheet_from(s, trim, &render_all(s))
}
fn sheet_from(s: &State, trim: bool, rendered: &[Vec<u8>]) -> Result<(Vec<u8>, Value)> {
    let mut frames = vec![];
    let mut chunks = vec![];
    let mut width = 0;
    let mut height = 1;
    for (f, data) in s.frames.iter().zip(rendered) {
        let (mut x, mut y, mut right, mut bottom) = (0, 0, s.w, s.h);
        if trim {
            x = s.w;
            y = s.h;
            right = 0;
            bottom = 0;
            for (i, p) in data.chunks_exact(4).enumerate() {
                if p[3] != 0 {
                    x = x.min(i % s.w);
                    y = y.min(i / s.w);
                    right = right.max(i % s.w + 1);
                    bottom = bottom.max(i / s.w + 1)
                }
            }
            if right == 0 {
                x = 0;
                y = 0;
                right = 1;
                bottom = 1
            }
        }
        let (w, h) = (right - x, bottom - y);
        frames.push(json!({"id":f.id,"rect":[width,0,w,h],"offset":[x,y],"source":[s.w,s.h],"pivot":f.pivot,"duration":f.ms}));
        chunks.push((data, x, y, w, h, width));
        width += w;
        height = height.max(h);
    }
    let mut bytes = vec![0; width * height * 4];
    for (data, x, y, w, h, dx) in chunks {
        for j in 0..h {
            let k = ((j + y) * s.w + x) * 4;
            let d = (j * width + dx) * 4;
            bytes[d..d + w * 4].copy_from_slice(&data[k..k + w * 4])
        }
    }
    Ok((
        png(width, height, &bytes)?,
        json!({"frames":frames,"tags":s.tags,"direction":s.play}),
    ))
}
pub fn export(s: &State, prefix: &Path) -> Result<()> {
    let io = |e: std::io::Error| e.to_string();
    let rendered = render_all(s);
    fs::write(prefix.with_extension("png"), png(s.w, s.h, &rendered[0])?).map_err(io)?;
    let (sheet, meta) = sheet_from(s, true, &rendered)?;
    fs::write(prefix.with_extension("sheet.png"), sheet).map_err(io)?;
    fs::write(
        prefix.with_extension("json"),
        serde_json::to_vec_pretty(&meta).unwrap(),
    )
    .map_err(io)?;
    let f = fs::File::create(prefix.with_extension("apng")).map_err(io)?;
    let mut enc = png::Encoder::new(BufWriter::new(f), s.w as u32, s.h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let seq = s.sequence();
    enc.set_animated(seq.len() as u32, if s.play == "once" { 1 } else { 0 })
        .map_err(|e| e.to_string())?;
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    for i in seq {
        let frame = &s.frames[i];
        writer
            .set_frame_delay(frame.ms, 1000)
            .map_err(|e| e.to_string())?;
        writer
            .write_image_data(&rendered[i])
            .map_err(|e| e.to_string())?
    }
    writer.finish().map_err(|e| e.to_string())
}
/// In-place gait preview. The floor moves left by the requested pixels per pose.
pub fn floor(s: &State, path: &Path, stride: i32) -> Result<()> {
    floor_timed(s, path, stride, None)
}
pub fn floor_timed(s: &State, path: &Path, stride: i32, speed: Option<i32>) -> Result<()> {
    ground(s, path, stride, speed.map(f64::from), 9, false)
}
pub fn ground(
    s: &State,
    path: &Path,
    stride: i32,
    speed: Option<f64>,
    period: i32,
    trajectory: bool,
) -> Result<()> {
    if !(2..=256).contains(&period) || speed.is_some_and(|x| !x.is_finite() || x.abs() > 8192.) {
        return err("invalid ground speed or period");
    }
    let pad = if trajectory { 12 } else { 0 };
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    let (w, h) = (s.w, s.h + 3 + pad);
    let mut enc = png::Encoder::new(BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let seq = s.sequence();
    enc.set_animated(seq.len() as u32, if s.play == "once" { 1 } else { 0 })
        .map_err(|e| e.to_string())?;
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let bottom = s
        .frames
        .iter()
        .filter_map(|f| {
            s.render(&f.id)
                .chunks_exact(4)
                .rposition(|p| p[3] != 0)
                .map(|p| p / w + 1)
        })
        .max()
        .unwrap_or(s.h);
    let mut elapsed = 0_i64;
    for (j, i) in seq.into_iter().enumerate() {
        let f = &s.frames[i];
        let delta = speed.map_or(j as i32 * stride, |v| {
            (elapsed as f64 * v / 1000.).round() as i32
        });
        let lift = if trajectory {
            s.preview_lift(elapsed as u32)
        } else {
            0
        };
        elapsed += f.ms as i64;
        let rgba = s.render(&f.id);
        let mut data = vec![0; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let k = (y * w + x) * 4;
                let bg = if y >= bottom + pad {
                    if (x as i32 + delta).rem_euclid(period) < 2 {
                        [92u8, 100, 92]
                    } else {
                        [121, 133, 116]
                    }
                } else {
                    [191, 201, 187]
                };
                let src = k.wrapping_sub((pad - lift) * w * 4);
                let a = rgba.get(src.wrapping_add(3)).copied().unwrap_or(0) as u32;
                for c in 0..3 {
                    data[k + c] = ((bg[c] as u32 * (255 - a)
                        + rgba.get(src.wrapping_add(c)).copied().unwrap_or(0) as u32 * a
                        + 127)
                        / 255) as u8
                }
                data[k + 3] = 255
            }
        }
        writer
            .set_frame_delay(f.ms, 1000)
            .and_then(|_| writer.write_image_data(&data))
            .map_err(|e| e.to_string())?;
    }
    writer.finish().map_err(|e| e.to_string())
}
