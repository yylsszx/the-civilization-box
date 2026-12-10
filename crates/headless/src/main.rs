//! Headless batch runner for long-horizon verification and seed sweeps.
//!
//!   cargo run -p headless -- --seed 7 --ticks 15000
//!   cargo run -p headless -- --sweep 8 --ticks 8000

use civ_core::engine::Engine;

fn main() {
    let mut seed = 7u64;
    let mut ticks = 15000u32;
    let mut sweep = 1u64;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--seed" => {
                if let Some(v) = args.next() {
                    seed = v.parse().unwrap_or(seed);
                }
            }
            "--ticks" => {
                if let Some(v) = args.next() {
                    ticks = v.parse().unwrap_or(ticks);
                }
            }
            "--sweep" => {
                if let Some(v) = args.next() {
                    sweep = v.parse().unwrap_or(1);
                }
            }
            _ => {}
        }
    }
    println!(
        "seed\tpop\ttribes\tsettle\tcivs\tmaxera\treward\twmLoss\tphi\twords\tbirths\tdeaths"
    );
    for s in seed..seed + sweep {
        let mut e = Engine::new(s);
        let report_every = (ticks / 10).max(1);
        let mut t = 0u32;
        while t < ticks {
            let step = report_every.min(ticks - t);
            e.tick_n(step);
            t += step;
            if sweep == 1 {
                println!(
                    "tick {}\tpop {}\ttribes {}\tsettle {}\tcivs {}\treward {:+.3}\twm {:.4}\tphi {:.3}",
                    e.tick,
                    e.agents.len(),
                    e.tribes.len(),
                    e.settlements.len(),
                    e.civs.len(),
                    e.mean_reward_window,
                    e.wm_ema,
                    e.superorg.phi
                );
            }
        }
        let known: f32 = e
            .agents
            .iter()
            .map(|a| a.lexicon.known_count() as f32)
            .sum::<f32>()
            / e.agents.len().max(1) as f32;
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{:+.3}\t{:.4}\t{:.3}\t{:.1}\t{}\t{}",
            s,
            e.agents.len(),
            e.tribes.len(),
            e.settlements.len(),
            e.civs.len(),
            e.civs.iter().map(|c| c.era).max().unwrap_or(0),
            e.mean_reward_window,
            e.wm_ema,
            e.superorg.phi,
            known,
            e.chronicle.total_births,
            e.chronicle.total_deaths
        );
    }
}
