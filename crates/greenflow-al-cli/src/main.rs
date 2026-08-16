use std::{fs, path::PathBuf};

use anyhow::Context;
use clap::Parser;
use greenflow_al_core::{demo_request, plan_experiments, PlanningRequest};

const MAX_INPUT_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Parser)]
#[command(
    name = "greenflow",
    version,
    about = "Constraint-aware active-learning planner for sustainable flow-chemistry experiments"
)]
struct Cli {
    #[arg(long)]
    input: Option<PathBuf>,
    #[arg(long)]
    compact: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let request = match cli.input {
        Some(path) => read_request(&path)?,
        None => demo_request(),
    };
    let response = plan_experiments(&request).context("domain evaluation failed")?;
    if cli.compact {
        println!("{}", serde_json::to_string(&response)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&response)?);
    }
    Ok(())
}

fn read_request(path: &PathBuf) -> anyhow::Result<PlanningRequest> {
    let metadata =
        fs::metadata(path).with_context(|| format!("failed to inspect {}", path.display()))?;
    anyhow::ensure!(metadata.is_file(), "input must be a regular file");
    anyhow::ensure!(
        metadata.len() <= MAX_INPUT_BYTES,
        "input exceeds {MAX_INPUT_BYTES} bytes"
    );
    let contents =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&contents)
        .with_context(|| format!("failed to parse {}", path.display()))
}
