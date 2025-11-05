mod config;
mod processor;
mod progress;

use anyhow::Result;
use clap::Command;

fn main() -> Result<()> {
    let matches = Command::new("fs_config_generator")
        .about("A tool to automatically generate missing fs_config entries based on file/folder location")
        .author("Danda420")
        .arg(clap::arg!(-p --partition <PARTITION> "Path to extracted partition folder").required(true))
        .arg(clap::arg!(-c --config <CONFIG> "Path to fs_config file").required(true))
        .arg(clap::arg!(-t --threads <THREADS> "Number of parallel threads to use").default_value("4"))
        .arg(clap::arg!(-q --quiet "Make fs_config generator quiet"))
        .get_matches();

    let config = config::Config::from_matches(&matches)?;
    processor::process_fs_config(&config)
}