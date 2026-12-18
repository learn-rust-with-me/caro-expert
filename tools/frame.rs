use crate::{Result, archive::open_zip, file_sha, require};
use png::{BitDepth, ColorType, Decoder, Transformations};
use std::{
    fs::File,
    io::{self, Cursor, Read},
    ops::Range,
    path::Path,
};
use zip::ZipArchive;

pub type Rgb = [u8; 3];
pub const BASELINE: Rgb = [23, 35, 52];
pub const CANDIDATE: Rgb = [14, 27, 49];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct Grid(pub isize, pub isize, pub f64);

pub fn png(bytes: &[u8]) -> Result<Frame> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("PNG dimensions overflow")?
    ];
    let info = reader.next_frame(&mut buffer)?;
    require(
        info.bit_depth == BitDepth::Eight,
        "unexpected PNG sample depth",
    )?;
    let bytes = &buffer[..info.buffer_size()];
    let pixels = match info.color_type {
        ColorType::Rgb => bytes.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect(),
        ColorType::Rgba => bytes.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect(),
        ColorType::Grayscale => bytes.iter().map(|&s| [s, s, s]).collect(),
        ColorType::GrayscaleAlpha => bytes.chunks_exact(2).map(|p| [p[0]; 3]).collect(),
        ColorType::Indexed => return Err("unexpected indexed PNG after expansion".into()),
    };
    Ok(Frame {
        width: info.width as usize,
        height: info.height as usize,
        pixels,
    })
}

fn bands(values: &[usize]) -> Option<Vec<Range<usize>>> {
    let peak = *values.iter().max()?;
    if peak == 0 {
        return None;
    }
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (index, &density) in values.iter().enumerate() {
        if density * 2 < peak {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.end == index => run.end += 1,
            _ => runs.push(index..index + 1),
        }
    }
    if runs.len() != 15 {
        return None;
    }
    let min = runs.iter().map(Range::len).min()?;
    let max = runs.iter().map(Range::len).max()?;
    if min < 8 || max - min > 3 || runs.windows(2).any(|pair| pair[1].start - pair[0].end > 4) {
        return None;
    }
    Some(runs)
}

impl Frame {
    pub fn at(&self, x: usize, y: usize) -> Rgb {
        self.pixels[y * self.width + x]
    }

    pub fn grid(&self, color: Rgb) -> Option<Grid> {
        let cutoff = self.width * 4 / 5;
        let mut xs = vec![0; cutoff];
        let mut ys = vec![0; self.height];
        for (y, row) in self.pixels.chunks_exact(self.width).enumerate() {
            for (x, p) in row[..cutoff].iter().enumerate() {
                if *p == color {
                    xs[x] += 1;
                    ys[y] += 1;
                }
            }
        }
        if xs.iter().sum::<usize>() < 2000 {
            return None;
        }
        let xs = bands(&xs)?;
        let ys = bands(&ys)?;
        let left = xs[0].start;
        let right = xs[14].end;
        let top = ys[0].start;
        let bottom = ys[14].end;
        let (w, h) = (right - left, bottom - top);
        if w.min(h) < 180 || w.abs_diff(h) > 4 {
            return None;
        }
        let count = (top..bottom)
            .map(|y| {
                self.pixels[y * self.width + left..y * self.width + right]
                    .iter()
                    .filter(|&&p| p == color)
                    .count()
            })
            .sum::<usize>();
        if (count as f64) < w as f64 * h as f64 * 0.7 {
            return None;
        }
        if ys.iter().any(|r| {
            xs.iter()
                .any(|c| self.at(c.start + c.len() / 2, r.start + r.len() / 2) != color)
        }) {
            return None;
        }
        Some(Grid(
            left as isize - 1,
            top as isize - 1,
            (w + h) as f64 / 2.0 + 2.0,
        ))
    }

    pub fn roi(&self, Grid(x, y, span): Grid) -> Result<(Range<usize>, Range<usize>)> {
        require(
            span.is_finite()
                && span >= 2.0
                && span <= self.width.max(self.height) as f64
                && (-1..self.width as isize).contains(&x)
                && (-1..self.height as isize).contains(&y),
            "invalid grid span",
        )?;
        let span = span as usize - 2;
        let (x, y) = ((x + 1) as usize, (y + 1) as usize);
        require(
            x + span <= self.width && y + span <= self.height,
            "grid lies outside image",
        )?;
        Ok((x..x + span, y..y + span))
    }

    pub fn cyan(&self, grid: Grid) -> Result<usize> {
        let (xs, ys) = self.roi(grid)?;
        Ok(ys
            .map(|y| {
                self.pixels[y * self.width + xs.start..y * self.width + xs.end]
                    .iter()
                    .filter(|&&[r, g, b]| {
                        i16::from(b) - i16::from(r) > 60 && i16::from(g) - i16::from(r) > 65
                    })
                    .count()
            })
            .sum())
    }
}

pub fn zip(path: &Path, digest: &str) -> Result<ZipArchive<File>> {
    require(file_sha(path)? == digest, "archive SHA-256 mismatch")?;
    let mut zip = open_zip(path)?;
    for index in 0..zip.len() {
        let mut item = zip.by_index(index)?;
        let size = io::copy(&mut item, &mut io::sink())?;
        require(size == item.size(), "invalid ZIP CRC/size")?;
    }
    Ok(zip)
}

pub fn member(zip: &mut ZipArchive<File>, name: &str) -> Result<Vec<u8>> {
    let mut item = zip.by_name(name)?;
    let mut out = Vec::new();
    item.read_to_end(&mut out)?;
    Ok(out)
}

impl Frame {
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut encoder = png::Encoder::new(
            File::create(path)?,
            self.width.try_into()?,
            self.height.try_into()?,
        );
        encoder.set_color(ColorType::Rgb);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(self.pixels.as_flattened())?;
        Ok(())
    }

    pub fn crop(&self, x: Range<usize>, y: Range<usize>) -> Result<Self> {
        require(
            x.start <= x.end && x.end <= self.width && y.start <= y.end && y.end <= self.height,
            "crop outside framebuffer",
        )?;
        let (width, height) = (x.len(), y.len());
        let mut pixels = Vec::with_capacity(width * height);
        for row in y {
            pixels.extend_from_slice(
                &self.pixels[row * self.width + x.start..row * self.width + x.end],
            );
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}
