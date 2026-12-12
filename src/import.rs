use super::*;
/// Import one PNG into an independent indexed document. Normalize invisible RGB.
pub fn png(path: &Path, id: String, quantize: bool) -> Result<State> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_limits(png::Limits {
        bytes: 8 * 1024 * 1024,
    });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w > 512 || h > 512 {
        return err("PNG exceeds 512x512");
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let mut palette = vec![[0; 4]];
    let mut lookup = Map::new();
    let mut indices = Vec::with_capacity(w * h);
    for p in buf[..frame.buffer_size()].chunks_exact(frame.color_type.samples()) {
        let color = match frame.color_type {
            png::ColorType::Rgba => [p[0], p[1], p[2], p[3]],
            png::ColorType::Rgb => [p[0], p[1], p[2], 255],
            png::ColorType::Grayscale => [p[0], p[0], p[0], 255],
            png::ColorType::GrayscaleAlpha => [p[0], p[0], p[0], p[1]],
            _ => return err("unexpected PNG color type"),
        };
        let index = if color[3] == 0 {
            0
        } else if let Some(&i) = lookup.get(&color) {
            i
        } else if palette.len() < 256 {
            let i = palette.len() as u8;
            palette.push(color);
            lookup.insert(color, i);
            i
        } else if quantize {
            let i = palette
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| {
                    p.iter()
                        .zip(color)
                        .map(|(&a, b)| (a as i32 - b as i32).pow(2))
                        .sum::<i32>()
                })
                .unwrap()
                .0 as u8;
            lookup.insert(color, i);
            i
        } else {
            return err("PNG exceeds 255 visible colors; set quantize:true to map excess colors");
        };
        indices.push(index)
    }
    let mut s = State::create(id, w, h, palette, Map::new())?;
    let key = s.placement("f1", "base")?;
    s.data.insert(s.cels[&key].data, Arc::new(indices));
    Ok(s)
}
