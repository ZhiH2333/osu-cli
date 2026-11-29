mod audio;
mod beatmap;
mod cli;
mod config;
mod game;
mod library;
mod render;
mod scores;
mod theme;
mod ui;

use clap::Parser;

use cli::{Cli, run};

fn main() {
    if let Err(err) = run(Cli::parse()) {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}
