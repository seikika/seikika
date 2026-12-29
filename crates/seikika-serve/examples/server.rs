//! `seikika serve` alone: the program a container needs, to measure what the other commands add.
//!
//!     cargo run -p seikika-serve --example server -- PORTAL [ADDRESS]
//!
//! It is not shipped. Set `DATABASE_URL` for Postgres; without it the store is in memory.

/// The allocator of the `seikika` program, so that the two compare.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(portal) = args.next() else {
        eprintln!("usage: server PORTAL [ADDRESS]");
        return std::process::ExitCode::from(2);
    };
    let listen = args.next().unwrap_or_else(|| "127.0.0.1:8080".into());
    seikika_serve::server::serve(
        std::path::Path::new(&portal),
        &listen,
        std::env::var("DATABASE_URL").ok(),
        None,
        std::env::var_os("SEIKIKA_FIXTURES").is_some(),
    )
}
