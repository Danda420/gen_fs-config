use crate::config::Config;
use crate::progress::bar::ProgressTracker;
use anyhow::Result;
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::thread;
use walkdir::WalkDir;

pub fn process_fs_config(config: &Config) -> Result<()> {
    let partition_name = config.get_partition_name();
    let existing_entries = read_existing_entries(&config.fs_config)?;
    let files_to_process = collect_files_to_process(config)?;
    let total_files = files_to_process.len();
    let missing_count = count_missing_entries(&files_to_process, &partition_name, &existing_entries)?;

    if !config.silent {
        if missing_count == 0 {
            println!("No missing entries found in fs_config.");
            println!();
            return Ok(());
        } else {
            println!("{} missing entries detected in fs_config, autogenerating...", missing_count);
        }
    }

    let progress_tracker = ProgressTracker::new(total_files, !config.silent && missing_count > 0);
    
    let (tx, rx) = std::sync::mpsc::channel();
    
    let chunk_size = (total_files + config.cores - 1) / config.cores;
    let chunks: Vec<Vec<PathBuf>> = files_to_process
        .chunks(chunk_size)
        .map(|chunk| chunk.to_vec())
        .collect();

    let handles: Vec<_> = chunks.into_iter().map(|chunk| {
        let config = config.clone();
        let partition = partition_name.clone();
        let existing = existing_entries.clone();
        let progress = progress_tracker.clone();
        let tx = tx.clone();

        thread::spawn(move || -> Result<()> {
            let mut results = Vec::new();
            process_chunk(chunk, &config, &partition, &existing, progress, &mut results)?;
            tx.send(results).map_err(|e| anyhow::anyhow!("Channel send error: {}", e))?;
            Ok(())
        })
    }).collect();

    for handle in handles {
        handle.join().unwrap()?;
    }

    drop(tx);

    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(&config.fs_config)?;

    for result_batch in rx {
        for line in result_batch {
            writeln!(file, "{}", line)?;
        }
    }

    progress_tracker.finish();
    
    if !config.silent && missing_count > 0 {
        println!();
    }
    Ok(())
}

fn read_existing_entries(path: &PathBuf) -> Result<HashSet<String>> {
    let mut entries = HashSet::new();
    
    if let Ok(file) = File::open(path) {
        for line in BufReader::new(file).lines() {
            if let Ok(line) = line {
                if let Some(path_part) = line.split_whitespace().next() {
                    entries.insert(path_part.to_string());
                }
            }
        }
    }
    Ok(entries)
}

fn collect_files_to_process(config: &Config) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    
    for entry in WalkDir::new(&config.extracted_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        
        if let Ok(relative_path) = path.strip_prefix(&config.extracted_dir) {
            if relative_path.as_os_str().is_empty() {
                continue;
            }
            files.push(relative_path.to_path_buf());
        }
    }
    Ok(files)
}

fn count_missing_entries(
    files_to_process: &[PathBuf],
    partition: &str,
    existing_entries: &HashSet<String>,
) -> Result<usize> {
    let mut missing_count = 0;

    for relative_path in files_to_process {
        if let Some(path_str) = relative_path.to_str() {
            if path_str.is_empty() {
                continue;
            }
            
            let entry_path = format!("{}/{}", partition, path_str);
            
            if !existing_entries.contains(&entry_path) {
                missing_count += 1;
            }
        }
    }
    Ok(missing_count)
}

fn process_chunk(
    chunk: Vec<PathBuf>,
    config: &Config,
    partition: &str,
    existing_entries: &HashSet<String>,
    progress: ProgressTracker,
    results: &mut Vec<String>,
) -> Result<()> {
    for relative_path in chunk {
        let full_path = config.extracted_dir.join(&relative_path);
        
        if let Some(path_str) = relative_path.to_str() {
            if path_str.is_empty() {
                progress.increment();
                continue;
            }
            
            let entry_path = format!("{}/{}", partition, path_str);
            
            if !existing_entries.contains(&entry_path) {
                let is_file = full_path.is_file();
                let processed_path = format!("/{}", path_str);

                if is_file {
                    let permissions = if processed_path.contains("/bin/") {
                        "0 2000 0755"
                    } else {
                        "0 0 0644"
                    };
                    results.push(format!("{} {}", entry_path, permissions));
                } else {
                    let permissions = if partition.contains("vendor") || partition.contains("odm") {
                        "0 2000 0755"
                    } else {
                        "0 0 0755"
                    };
                    results.push(format!("{} {}", entry_path, permissions));
                }
            }
        }
        progress.increment();
    }
    Ok(())
}