// Inserted only in a scratch copy of iced_tiny_skia::Renderer.
// Replay the current layers into independent pixmaps before presentation.
impl Renderer {
    pub fn draw(
        &mut self,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: &mut tiny_skia::Mask,
        viewport: &Viewport,
        damage: &[Rectangle],
        background_color: Color,
    ) {
        if pixels.width() != 1200 || pixels.height() != 840 {
            return self.paint(pixels, clip_mask, viewport, damage, background_color, false);
        }
        let mut seed = pixels.to_owned();
        eprintln!("PIX begin");
        let mut strip = Vec::new();
        save_strip(pixels, &mut strip);
        self.paint(pixels, clip_mask, viewport, damage, background_color, true);
        save_strip(pixels, &mut strip);

        // Use independent caches for all scratch draws. The first replay
        // tests pixel equivalence of this method with the live engine.
        let live = std::mem::replace(&mut self.engine, Engine::new());
        let mut mask = tiny_skia::Mask::new(1200, 840).unwrap();
        let mut scratch = seed.clone();
        self.paint(&mut scratch.as_mut(), &mut mask, viewport, damage, background_color, false);
        save_strip(&scratch.as_mut(), &mut strip);

        // Widen only the old multi-line result's right edge during reset.
        let mut wide = damage.to_vec();
        for rect in &mut wide {
            if (rect.y - 179.6).abs() < 0.01 && rect.x == 876.0 && rect.width > 240.0 {
                rect.width += 2.0;
            }
        }
        self.engine = Engine::new();
        self.paint(&mut seed.as_mut(), &mut mask, viewport, &wide, background_color, false);
        save_strip(&seed.as_mut(), &mut strip);

        // A fresh full repaint is the per-state reference, never presented.
        self.engine = Engine::new();
        let full = [Rectangle::with_size(viewport.logical_size())];
        self.paint(&mut scratch.as_mut(), &mut mask, viewport, &full, background_color, false);
        save_strip(&scratch.as_mut(), &mut strip);
        self.engine = live;
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true).append(true)
            .open(std::env::var_os("P011_STRIPS").unwrap()).unwrap();
        file.write_all(&strip).unwrap();
        eprintln!("PIX end");
    }
}

fn save_strip(pixels: &tiny_skia::PixmapMut<'_>, out: &mut Vec<u8>) {
    let image = pixels.as_ref();
    for row in image.data().chunks_exact(1200 * 4).skip(178).take(100) {
        out.extend_from_slice(&row[1000 * 4..1150 * 4]);
    }
}

fn watch(pixels: &tiny_skia::PixmapMut<'_>, stage: &str, bounds: Rectangle) {
    use std::fmt::Write;
    let image = pixels.as_ref();
    let mut samples = String::new();
    for (x, y) in [(1033, 246), (1036, 246), (1100, 236), (1141, 190),
                   (1142, 190), (1143, 190), (1144, 190), (1145, 190)] {
        let i = 4 * (y * 1200 + x);
        let p = &image.data()[i..i+3];
        write!(samples, " {:02x}{:02x}{:02x}", p[2], p[1], p[0]).unwrap();
    }
    eprintln!("PIX {stage} {} {} {} {}{samples}", bounds.x, bounds.y, bounds.width, bounds.height);
}
