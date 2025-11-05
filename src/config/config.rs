use anyhow::{anyhow, Result};
use clap::ArgMatches;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub extracted_dir: PathBuf,
    pub fs_config: PathBuf,
    pub cores: usize,
    pub silent: bool,
}

impl Config {
    pub fn from_matches(matches: &ArgMatches) -> Result<Self> {
        let extracted_dir = PathBuf::from(matches.get_one::<String>("partition").unwrap());
        let fs_config = PathBuf::from(matches.get_one::<String>("config").unwrap());
        
        let cores = matches.get_one::<String>("threads")
            .unwrap()
            .parse::<usize>()
            .map_err(|_| anyhow!("Invalid thread count"))?;

        let silent = matches.get_flag("quiet");

        if !extracted_dir.exists() {
            return Err(anyhow!("Partition directory does not exist: {:?}", extracted_dir));
        }

        Ok(Self {
            extracted_dir,
            fs_config,
            cores,
            silent,
        })
    }

    pub fn get_partition_name(&self) -> String {
        self.extracted_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string()
    }
}