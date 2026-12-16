#!/usr/bin/env python3
"""Create a temporary instrumented build using a private source copy and rustc wrapper."""
import hashlib
import json
from pathlib import Path
import shutil
import sys

LIB = "7e92fe50c473b57a433cb82fd9a866b0a5be11c2b79844c82fe26d816011a486"
ENGINE = "e127c9156b39ce8f355f81aeae2dba3417b60623ce48ceabd50367b3c3456f13"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def replace(src, key, new):
    if src.count(key) != 1:
        raise ValueError("unexpected source for " + key)
    return src.replace(key, new)


def renderer(lib, engine):
    # Record the actual physical damage rectangles. Buffer primitive-level
    # records until the end of the frame, outside the individual stopwatches.
    lib += r"""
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
"""
    lib = replace(lib, "for &damage_bounds in damage {",
                  "let timer = std::time::Instant::now();\n        for &damage_bounds in damage {")
    token = "let damage_bounds = damage_bounds * scale_factor;"
    lib = replace(lib, token, token + '\n            record("damage", damage_bounds, 0);')
    lib = replace(lib, "self.engine.trim();", "self.engine.trim();\n        flush(timer.elapsed().as_nanos());")
    # Group timing includes call dispatch, intersection and draw substeps.
    for ident, marker in (("texts", "if !layer.text.is_empty() {"),
                          ("quads", "if !layer.quads.is_empty() {")):
        start = lib.index(marker) + len(marker)
        end = lib.index("render_span.finish();", start)
        lib = (lib[:start] + "let p11 = std::time::Instant::now();" + lib[start:end]
               + 'record("' + ident + '", layer_bounds, p11.elapsed().as_nanos());\n                    ' + lib[end:])
    engine = replace(engine, "let transform = into_transform(transformation);",
                     "let p11_quad = std::time::Instant::now();\n        let transform = into_transform(transformation);")
    token = "        if border_width > 0.0 {"
    engine = replace(engine, token, '''        crate::record("quad_fill", physical_bounds, p11_quad.elapsed().as_nanos());
''' + token)
    token = "    }\n\n    pub fn draw_text("
    engine = replace(engine, token, '''        crate::record("quad", physical_bounds, p11_quad.elapsed().as_nanos());
''' + token)
    engine = replace(engine, "    clip_mask.clear();",
                     "    let p11_clip = std::time::Instant::now();\n    clip_mask.clear();")
    start = engine.index("pub fn adjust_clip_mask(")
    end = engine.index("\n}", start)
    engine = engine[:end] + '\n    crate::record("adjust_clip", bounds, p11_clip.elapsed().as_nanos());' + engine[end:]
    for kind in ("stroke", "fill"):
        call = "pixels." + kind + "_path("
        start = engine.index(call, engine.index("pub fn draw_primitive("))
        end = engine.index("\n                );", start) + len("\n                );")
        engine = (engine[:start] + "let p11 = std::time::Instant::now();\n                "
                  + engine[start:end] + '\n                crate::record("' + kind
                  + '", physical_bounds, p11.elapsed().as_nanos());' + engine[end:])
    return lib, engine


def board(source):
    token = "self.piece_geometry.clear();"
    source = replace(source, token, '''let clear = std::time::Instant::now();
        self.piece_geometry.clear();
        eprintln!("P11 piece_clear {}", clear.elapsed().as_nanos());''')
    token = "let piece_geometry=state.piece_geometry.draw_with_bounds(renderer,damage_bounds,|f| {"
    source = replace(source, token, '''let mut rebuilt=false;
            let timer=std::time::Instant::now();
            ''' + token + '\n            rebuilt=true;')
    source = replace(source, "layers.push(piece_geometry);",
                     '''eprintln!("P11 piece_lookup {} {}", timer.elapsed().as_nanos(), u8::from(rebuilt));
            layers.push(piece_geometry);''')
    return source


def main():
    app, crate, work, out = map(Path, sys.argv[1:])
    if (app / "src").resolve() == Path("src").resolve() or app.resolve() == Path(__file__).resolve().parents[1]:
        raise ValueError("a separate build copy is required")
    if sha(crate/"src/lib.rs") != LIB or sha(crate/"src/engine.rs") != ENGINE:
        raise ValueError("iced_tiny_skia source digest")
    private = work/"renderer"
    shutil.copytree(crate, private)
    lib, engine = renderer((private/"src/lib.rs").read_text(), (private/"src/engine.rs").read_text())
    files = [private/"src/lib.rs", private/"src/engine.rs", app/"src/ui_board.rs"]
    changes = {}
    for path, src in zip(files, (lib, engine, board(files[2].read_text()))):
        before = sha(path)
        path.write_text(src)
        changes[path.name] = [before, sha(path)]
    (out/"instrumentation.json").write_text(json.dumps(changes, indent=2))
    # The registry and checkout stay untouched. Only rustc's source input
    # for this exact dependency changes in the isolated probe build.
    script = work/"wrapper.py"
    script.write_text("""#!/usr/bin/env python3
import os, sys
args = sys.argv[1:]
if '--crate-name' in args and args[args.index('--crate-name')+1] == 'iced_tiny_skia':
    idx, = [i for i,v in enumerate(args) if v.endswith('/iced_tiny_skia-0.14.1/src/lib.rs')]
    args[idx] = """ + repr(str(private/"src/lib.rs")) + """
os.execv(args[0], args)
""")
    script.chmod(0o755)


if __name__ == "__main__":
    main()
