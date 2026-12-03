//! Runs missions and prints one JSON report per mission.

use clap::Parser;

#[derive(Parser)]
#[command(about = "Simulate a mobile base: plan, smooth, follow, record telemetry")]
struct Args {
    /// Grid size in cells (square).
    #[arg(long, default_value_t = 60)]
    size: usize,
    /// Fraction of cells blocked.
    #[arg(long, default_value_t = 0.15)]
    density: f64,
    /// First seed; missions use seed, seed+1, ...
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Number of missions.
    #[arg(long, default_value_t = 5)]
    missions: u64,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    for i in 0..args.missions {
        let mission = sim::Mission { size: args.size, obstacle_density: args.density, seed: args.seed + i };
        let (report, frames) = sim::run(&mission);
        let bytes: usize = frames.iter().map(|f| telemetry::encode(f).len()).sum();
        println!("{}", serde_json::json!({ "report": report, "telemetry_bytes": bytes }));
    }
    Ok(())
}
