//! Measure one linker process without logging its arguments or environment.
//! Build as link.exe outside PATH and point Cargo at that absolute file.
use std::env;
use std::process::{Command, ExitStatus};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn measure() -> Result<ExitStatus, Box<dyn std::error::Error>> {
    let linker = std::path::PathBuf::from(env::var_os("BENCH_LINKER").ok_or("BENCH_LINKER")?);
    let out = std::path::PathBuf::from(env::var_os("BENCH_TRACE").ok_or("BENCH_TRACE")?);
    if !linker.is_absolute() || linker.canonicalize()? == env::current_exe()?.canonicalize()? {
        return Err("expected absolute path to the real linker".into());
    }
    let epoch = SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros();
    let start = Instant::now();
    let status = Command::new(linker).args(env::args_os().skip(1)).status()?;
    let us = start.elapsed().as_micros();
    let trace = format!(
        "{{\"started_us\":{epoch},\"duration_us\":{us},\"ok\":{}}}",
        status.success()
    );
    std::fs::write(
        out.join(format!("{epoch}-{}.json", std::process::id())),
        trace,
    )?;
    Ok(status)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::process::exit(measure()?.code().unwrap_or(1))
}
