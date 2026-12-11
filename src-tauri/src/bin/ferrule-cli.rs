//! `ferrule-cli`: read Ferrule's library from a terminal or another agent. See `ferrule-cli --help`.

use ferrule_lib::cli::{run, Context, EXIT_FAILED};
use ferrule_lib::harness::home_dir;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(home) = home_dir() else {
        eprintln!("Could not find your home folder (USERPROFILE is not set).");
        std::process::exit(EXIT_FAILED);
    };
    let out = run(&args, &Context::for_home(&home));
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    std::process::exit(out.code);
}
