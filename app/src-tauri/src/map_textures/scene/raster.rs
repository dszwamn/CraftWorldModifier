//! Rasterize indexed, textured triangles into a small transparent preview.
//! The original sheets live only for the duration of one composition.
use super::*;

pub(super) struct Sheet {
    w: usize,
    h: usize,
    channels: usize,
    bytes: Vec<u8>,
}
impl Sheet {
    pub(super) fn decode(file: &Stamp, remaining: &mut usize) -> Option<Self> {
        let bytes = file.read()?;
        let mut png =
            png::Decoder::new_with_limits(Cursor::new(&bytes), png::Limits { bytes: 24 << 20 });
        png.set_ignore_text_chunk(true);
        png.set_ignore_iccp_chunk(true);
        png.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let info = png.read_header_info().ok()?;
        let (w, h) = (info.width as usize, info.height as usize);
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || w * h > 4096 * 1024 {
            return None;
        }
        *remaining = remaining.checked_sub(w * h)?;
        let mut reader = png.read_info().ok()?;
        if reader.info().animation_control.is_some() {
            return None;
        }
        let size = reader.output_buffer_size()?;
        if size > w * h * 4 {
            return None;
        }
        let mut buf = vec![0; size];
        let frame = reader.next_frame(&mut buf).ok()?;
        let channels = frame.color_type.samples();
        if frame.width as usize != w
            || frame.height as usize != h
            || frame.bit_depth != png::BitDepth::Eight
            || frame.color_type == png::ColorType::Indexed
            || size != w * h * channels
        {
            return None;
        }
        reader.finish().ok()?;
        Some(Self {
            w,
            h,
            channels,
            bytes: buf,
        })
    }
    fn rgba(&self, uv: [f64; 2], color: [u8; 4]) -> [u8; 4] {
        let x = ((uv[0] * self.w as f64) as usize).min(self.w - 1);
        let y = ((uv[1] * self.h as f64) as usize).min(self.h - 1);
        let p = &self.bytes[(y * self.w + x) * self.channels..];
        let a = if self.channels == 2 || self.channels == 4 {
            p[self.channels - 1]
        } else {
            255
        };
        let mut sample = if self.channels < 3 {
            [p[0], p[0], p[0], a]
        } else {
            [p[0], p[1], p[2], a]
        };
        for (dst, c) in sample.iter_mut().zip(color) {
            *dst = ((*dst as u16 * c as u16 + 127) / 255) as u8;
        }
        sample
    }
}

fn screen(a: Vertex, b: Vertex, c: Vertex) -> f64 {
    (b.p[0] - a.p[0]) * (c.p[1] - a.p[1]) - (b.p[1] - a.p[1]) * (c.p[0] - a.p[0])
}
fn span(min: f64, max: f64, limit: usize) -> std::ops::Range<usize> {
    (min.floor() as usize).min(limit)..(max.ceil() as usize).min(limit)
}

struct Target {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
    owners: Vec<usize>,
    remaining: usize,
}
impl Target {
    fn triangle(
        &mut self,
        verts: [Vertex; 3],
        src: &Sheet,
        layer: &Layer,
        number: usize,
    ) -> Option<()> {
        let [a, b, c] = verts;
        let det = screen(a, b, c);
        if det.abs() < 1e-8 {
            return Some(());
        }
        let inv = 1. / det;
        let range = |i: usize, max| {
            span(
                a.p[i].min(b.p[i]).min(c.p[i]),
                a.p[i].max(b.p[i]).max(c.p[i]),
                max,
            )
        };
        let cols = range(0, self.w);
        let rows = range(1, self.h);
        self.remaining = self.remaining.checked_sub(cols.len() * rows.len())?;
        for y in rows {
            let dy = y as f64 + 0.5 - a.p[1];
            for x in cols.clone() {
                let i = y * self.w + x;
                if self.owners[i] == number {
                    continue;
                }
                let dx = x as f64 + 0.5 - a.p[0];
                let wb = (dx * (c.p[1] - a.p[1]) - dy * (c.p[0] - a.p[0])) * inv;
                let wc = ((b.p[0] - a.p[0]) * dy - (b.p[1] - a.p[1]) * dx) * inv;
                let wa = 1. - wb - wc;
                if wa.min(wb).min(wc) < -0.0000001 {
                    continue;
                }
                let tex = |n: usize| wa * a.uv[n] + wb * b.uv[n] + wc * c.uv[n];
                let pixel = src.rgba([tex(0), tex(1)], layer.rgba);
                if pixel[3] == 0 {
                    continue;
                }
                self.owners[i] = number;
                let dst = &mut self.rgba[i * 4..i * 4 + 4];
                if layer.additive && dst[3] > 0 {
                    for n in 0..3 {
                        dst[n] =
                            dst[n].saturating_add((pixel[n] as u16 * pixel[3] as u16 / 255) as u8);
                    }
                    dst[3] = dst[3].max(pixel[3]);
                } else if pixel[3] == 255 || dst[3] == 0 {
                    dst.copy_from_slice(&pixel);
                } else {
                    over(dst, &pixel);
                }
            }
        }
        Some(())
    }
}

pub(super) fn paint(
    layers: &[Layer],
    sheets: &HashMap<String, Sheet>,
    scale: f64,
) -> Option<Picture> {
    let (mut left, mut right, mut bottom, mut top) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for l in layers {
        for v in &l.vertices {
            let [x, y] = v.p;
            if !(x.abs() <= 32768. && y.abs() <= 32768.) {
                return None;
            }
            left = left.min(x);
            right = right.max(x);
            bottom = bottom.min(y);
            top = top.max(y);
        }
    }
    let extent = (top - bottom).max(right - left);
    if !extent.is_finite() || extent <= 0.5 {
        return None;
    }
    let s = 252. / extent;
    let w = (((right - left) * s).ceil() as usize + 2).min(256);
    let h = (((top - bottom) * s).ceil() as usize + 2).min(256);
    let mut target = Target {
        w,
        h,
        rgba: vec![0; w * h * 4],
        owners: vec![0; w * h],
        remaining: 16 << 20,
    };
    for (n, l) in layers.iter().enumerate() {
        let sheet = sheets.get(&l.sprite)?;
        let vertices = l
            .vertices
            .iter()
            .map(|v| Vertex {
                uv: v.uv,
                p: [(v.p[0] - left) * s + 1., (top - v.p[1]) * s + 1.],
            })
            .collect::<Vec<_>>();
        for t in l.indices.chunks_exact(3) {
            target.triangle(
                [
                    *vertices.get(t[0])?,
                    *vertices.get(t[1])?,
                    *vertices.get(t[2])?,
                ],
                sheet,
                l,
                n + 1,
            )?;
        }
    }
    // Tight bounds on visible pixels avoid shrinking a small actor to fit
    // the transparent padding of a large atlas attachment.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (i, p) in target.rgba.chunks_exact(4).enumerate() {
        if p[3] < 8 {
            continue;
        }
        x0 = x0.min(i % w);
        x1 = x1.max(i % w + 1);
        y0 = y0.min(i / w);
        y1 = y1.max(i / w + 1);
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (cols, rows) = ((x1 - x0).div_ceil(2), (y1 - y0).div_ceil(2));
    let mut pixels = Vec::with_capacity(cols * rows * 4);
    for y in (y0..y1).step_by(2) {
        for x in (x0..x1).step_by(2) {
            let mut acc = [0u32; 4];
            let mut count = 0;
            for yy in y..(y + 2).min(y1) {
                for xx in x..(x + 2).min(x1) {
                    let at = (yy * w + xx) * 4;
                    let p = &target.rgba[at..at + 4];
                    let a = p[3] as u32;
                    for k in 0..3 {
                        acc[k] += a * p[k] as u32;
                    }
                    acc[3] += a;
                    count += 1;
                }
            }
            for item in &acc[..3] {
                pixels.push(((item + acc[3] / 2) / acc[3].max(1)) as u8);
            }
            pixels.push(((acc[3] + count / 2) / count) as u8);
        }
    }
    let src = encode(&pixels, cols, rows)?;
    if src.len() > 96 << 10 {
        return None;
    }
    Some(Picture {
        src,
        width: (x1 - x0) as f64 / s * scale,
        height: (y1 - y0) as f64 / s * scale,
        layers: layers.len(),
        anchor_x: ((1. - left * s - x0 as f64) / (x1 - x0) as f64).clamp(0., 1.),
        anchor_y: ((1. + top * s - y0 as f64) / (y1 - y0) as f64).clamp(0., 1.),
    })
}
