use caro_tools::{Result, require};
use serde_json::Value;
use std::{env, fs};
fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let report: Value = serde_json::from_slice(&fs::read(args.next().ok_or("missing summary")?)?)?;
    match args.next().as_deref() {
        Some("execution") => {
            require(
                report["execution_gate"] == "PASS",
                "execution/latency/tactical gate failed",
            )?;
            println!(
                "STRENGTH_SCREEN={}",
                report["strength_gate"]
                    .as_str()
                    .ok_or("missing strength gate")?
            );
            Ok(())
        }
        Some("strength") => require(
            report["strength_gate"] == "PASS",
            "strength not established; retain candidate, do not rerun selectively or promote",
        ),
        Some("performance") => {
            require(report["execution_gate"] == "PASS", "execution gate")?;
            require(
                report["performance_gate"] == "PASS",
                "performance not established; do not promote or rerun selectively",
            )
        }
        _ => Err("unknown summary check".into()),
    }
}
