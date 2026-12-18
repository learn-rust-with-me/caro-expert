use caro_tools::{Result, notices, root};
use std::{env, path::PathBuf};

fn main() -> Result<()> {
    let [destination, platform]: [_; 2] = env::args_os()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: stage-release-notices DESTINATION TARGET")?;
    let platform = platform.into_string().map_err(|_| "target must be UTF-8")?;
    notices::stage(&root(), &PathBuf::from(destination), &platform)
}
