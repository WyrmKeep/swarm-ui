mod bench;
mod brief;
mod check;
mod cmd;
mod history;
mod profiles;
mod resume;
mod store;
mod text;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args = cmd::Args::parse(std::env::args().skip(1));
    match cmd::run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("swarm: {message}");
            ExitCode::FAILURE
        }
    }
}
