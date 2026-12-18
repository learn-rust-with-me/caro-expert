use caro_tools::{Flags, Result, json_bytes, p008, require};
use std::{
    env, fs,
    io::{self, Write},
};

fn main() -> Result<()> {
    let mut flags = Flags::parse()?;
    let directory = flags.path("--directory")?;
    let target = p008::Target::named(&flags.string("--platform")?)?;
    let head = flags.string("--head")?;
    let run = flags.string("--run")?;
    let attempt = flags.string("--attempt")?.parse()?;
    let output = flags.optional_path("--output");
    flags.finish()?;
    let root = env::current_dir()?;
    require(
        p008::git(&root, &["rev-parse", "HEAD"])? == head,
        "review checkout mismatch",
    )?;
    let result = json_bytes(&p008::verify(
        &root, &directory, target, &head, &run, attempt,
    )?)?;
    if let Some(path) = output {
        fs::write(path, &result)?;
    }
    io::stdout().write_all(&result)?;
    Ok(())
}
