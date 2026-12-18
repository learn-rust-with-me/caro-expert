use caro_tools::{Result, file_sha, json_bytes, require, root};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

const LIB: &str = "7e92fe50c473b57a433cb82fd9a866b0a5be11c2b79844c82fe26d816011a486";
const ENGINE: &str = "e127c9156b39ce8f355f81aeae2dba3417b60623ce48ceabd50367b3c3456f13";
const TRACE: &str = r#"
std::thread_local! {
    static TRACE: std::cell::RefCell<Vec<(&'static str, Rectangle, u128)>> =
        std::cell::RefCell::new(Vec::new());
}
fn record(kind: &'static str, bounds: Rectangle, ns: u128) {
    TRACE.with(|v| v.borrow_mut().push((kind, bounds, ns)));
}
fn flush(ns: u128) {
    use std::fmt::Write;
    let mut lines = String::new();
    TRACE.with(|v| {
        for (kind, b, dt) in v.borrow_mut().drain(..) {
            writeln!(&mut lines, "P11 {} {} {} {} {} {}", kind, dt, b.x, b.y, b.width, b.height).unwrap();
        }
    });
    eprintln!("{}P11 draw {}", lines, ns);
}
"#;

fn replace(source: &mut String, key: &str, new: &str) -> Result<()> {
    require(
        source.matches(key).count() == 1,
        format!("unexpected source for {key}"),
    )?;
    let start = source.find(key).unwrap();
    source.replace_range(start..start + key.len(), new);
    Ok(())
}

fn find(source: &str, key: &str, start: usize) -> Result<usize> {
    source[start..]
        .find(key)
        .map(|index| index + start)
        .ok_or_else(|| format!("missing renderer marker {key}").into())
}

fn renderer(lib: &mut String, engine: &mut String) -> Result<()> {
    lib.push_str(TRACE);
    replace(
        lib,
        "for &damage_bounds in damage {",
        "let timer = std::time::Instant::now();\n        for &damage_bounds in damage {",
    )?;
    let token = "let damage_bounds = damage_bounds * scale_factor;";
    replace(
        lib,
        token,
        &format!("{token}\n            record(\"damage\", damage_bounds, 0);"),
    )?;
    replace(
        lib,
        "self.engine.trim();",
        "self.engine.trim();\n        flush(timer.elapsed().as_nanos());",
    )?;
    for (kind, marker) in [
        ("texts", "if !layer.text.is_empty() {"),
        ("quads", "if !layer.quads.is_empty() {"),
    ] {
        let start = find(lib, marker, 0)? + marker.len();
        let end = find(lib, "render_span.finish();", start)?;
        lib.insert_str(
            end,
            &format!(
                "record(\"{kind}\", layer_bounds, p11.elapsed().as_nanos());\n                    "
            ),
        );
        lib.insert_str(start, "let p11 = std::time::Instant::now();");
    }

    replace(
        engine,
        "let transform = into_transform(transformation);",
        "let p11_quad = std::time::Instant::now();\n        let transform = into_transform(transformation);",
    )?;
    let token = "        if border_width > 0.0 {";
    replace(
        engine,
        token,
        &format!(
            "        crate::record(\"quad_fill\", physical_bounds, p11_quad.elapsed().as_nanos());\n{token}"
        ),
    )?;
    let token = "    }\n\n    pub fn draw_text(";
    replace(
        engine,
        token,
        &format!(
            "        crate::record(\"quad\", physical_bounds, p11_quad.elapsed().as_nanos());\n{token}"
        ),
    )?;
    replace(
        engine,
        "    clip_mask.clear();",
        "    let p11_clip = std::time::Instant::now();\n    clip_mask.clear();",
    )?;
    let start = find(engine, "pub fn adjust_clip_mask(", 0)?;
    let end = find(engine, "\n}", start)?;
    engine.insert_str(
        end,
        "\n    crate::record(\"adjust_clip\", bounds, p11_clip.elapsed().as_nanos());",
    );
    for kind in ["stroke", "fill"] {
        let start = find(
            engine,
            &format!("pixels.{kind}_path("),
            find(engine, "pub fn draw_primitive(", 0)?,
        )?;
        let token = "\n                );";
        let end = find(engine, token, start)? + token.len();
        engine.insert_str(end,&format!("\n                crate::record(\"{kind}\", physical_bounds, p11.elapsed().as_nanos());"));
        engine.insert_str(
            start,
            "let p11 = std::time::Instant::now();\n                ",
        );
    }
    Ok(())
}

fn board(source: &mut String, extra: bool) -> Result<()> {
    replace(
        source,
        "self.piece_geometry.clear();",
        concat!(
            "let clear = std::time::Instant::now();\n",
            "        self.piece_geometry.clear();\n",
            "        eprintln!(\"P11 piece_clear {}\", clear.elapsed().as_nanos());"
        ),
    )?;
    let token =
        "let piece_geometry=state.piece_geometry.draw_with_bounds(renderer,damage_bounds,|f| {";
    replace(
        source,
        token,
        &format!(
            "let mut rebuilt=false;\n            let timer=std::time::Instant::now();\n            {token}\n            rebuilt=true;"
        ),
    )?;
    replace(
        source,
        "layers.push(piece_geometry);",
        concat!(
            "eprintln!(\"P11 piece_lookup {} {}\", timer.elapsed().as_nanos(), u8::from(rebuilt));\n",
            "            layers.push(piece_geometry);"
        ),
    )?;
    if extra {
        for (kind, token) in [
            ("snapshot_sync", "state.sync(self);"),
            ("mark_encode", "mark(f,g.center(p),g.cell,side,c);"),
        ] {
            replace(
                source,
                token,
                &format!(
                    "let p11_clock=std::time::Instant::now();{token}eprintln!(\"P11 {kind} {{}}\",p11_clock.elapsed().as_nanos());"
                ),
            )?;
        }
        replace(
            source,
            "rebuilt=true;",
            "rebuilt=true; let build_clock=std::time::Instant::now();",
        )?;
        let token = "});\n            eprintln!(\"P11 piece_lookup";
        replace(
            source,
            token,
            &format!(
                "eprintln!(\"P11 geometry {{}}\",build_clock.elapsed().as_nanos());\n            {token}"
            ),
        )?;
    }
    Ok(())
}

fn copy_directory(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let output = dest.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_directory(&entry.path(), &output)?;
        } else {
            require(kind.is_file(), "unexpected renderer file type")?;
            fs::copy(entry.path(), output)?;
        }
    }
    Ok(())
}

fn copy_renderer(source: &Path, target: &Path) -> Result<()> {
    require(
        file_sha(&source.join("src/lib.rs"))? == LIB
            && file_sha(&source.join("src/engine.rs"))? == ENGINE,
        "iced_tiny_skia source digest",
    )?;
    copy_directory(source, target)
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|arg| arg == "--copy-renderer") {
        let [_, source, target]: [_; 3] = args
            .try_into()
            .map_err(|_| "usage: p011-first-build --copy-renderer SOURCE DEST")?;
        return copy_renderer(Path::new(&source), Path::new(&target));
    }
    let extra = args.last().is_some_and(|arg| arg == "--extra-board");
    if extra {
        args.pop();
    }
    let [app, source, work, out]: [PathBuf; 4] = args
        .into_iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: p011-first-build APP RENDERER SCRATCH EVIDENCE [--extra-board]")?;
    let real_src = app.join("src").canonicalize()?;
    require(
        real_src != root().join("src").canonicalize()?
            && real_src != env::current_dir()?.join("src").canonicalize()?,
        "a separate build copy is required",
    )?;
    let private = work.join("renderer");
    copy_renderer(&source, &private)?;
    let lib = private.join("src/lib.rs");
    let engine = private.join("src/engine.rs");
    let board_path = real_src.join("ui_board.rs");
    let (mut lib_text, mut engine_text, mut board_text) = (
        fs::read_to_string(&lib)?,
        fs::read_to_string(&engine)?,
        fs::read_to_string(&board_path)?,
    );
    renderer(&mut lib_text, &mut engine_text)?;
    board(&mut board_text, extra)?;
    let mut changes = BTreeMap::new();
    for (path, source) in [
        (lib, lib_text),
        (engine, engine_text),
        (board_path, board_text),
    ] {
        let before = file_sha(&path)?;
        fs::write(&path, &source)?;
        changes.insert(
            path.file_name().unwrap().to_string_lossy().into_owned(),
            [before, file_sha(&path)?],
        );
        if extra {
            fs::write(out.join(path.file_name().unwrap()), source)?;
        }
    }
    fs::write(
        out.join("instrumentation.json"),
        json_bytes(&json!(changes))?,
    )?;
    Ok(())
}
