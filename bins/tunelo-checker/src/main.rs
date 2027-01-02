mod cli;
mod error;
mod job;
mod output;
mod run;

use clap::Parser;

use self::cli::Cli;

fn main() {
    let cli = Cli::parse();
    match cli.execute() {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(2);
        }
    }
}
