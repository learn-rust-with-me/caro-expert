use caro_tools::{Result, require};
use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
};

fn compiler() -> Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let compiler = args.next().ok_or("missing rustc wrapper command")?;
    let mut args = args.collect::<Vec<_>>();
    if args
        .windows(2)
        .any(|pair| pair[0] == "--crate-name" && pair[1] == "iced_tiny_skia")
    {
        let files: Vec<_> = args
            .iter()
            .enumerate()
            .filter(|(_, arg)| Path::new(arg).ends_with("iced_tiny_skia-0.14.1/src/lib.rs"))
            .map(|(i, _)| i)
            .collect();
        require(
            files.len() == 1,
            "unexpected iced_tiny_skia compiler arguments",
        )?;
        let source =
            env::var_os("CARO_PRIVATE_RENDERER").ok_or("missing private renderer source")?;
        require(
            Path::new(&source).is_absolute() && Path::new(&source).is_file(),
            "invalid private renderer source",
        )?;
        args[files[0]] = source;
    }
    let mut command = Command::new(compiler);
    command.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec().into())
    }
    #[cfg(not(unix))]
    {
        Ok(ExitCode::from(
            command
                .status()?
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .unwrap_or(1),
        ))
    }
}

fn main() -> ExitCode {
    match compiler() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
