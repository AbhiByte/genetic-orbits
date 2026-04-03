use rand::SeedableRng;
use rand::rngs::SmallRng;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

use crate::trajectory::evaluator::EvaluatorConfig;
use crate::trajectory::individual::Individual;
use crate::trajectory::trajectory::Trajectory;

use super::{
    memetic::{polish, MemeticConfig},
    nsga2::{step_generation, GenerationResult, Nsga2Config},
    pareto::ParetoFront,
    population::{Population, PopulationStats},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlgorithmVariant {
    Nsga2,
    Nsga2Memetic {
        memetic_fraction: f64, // top fraction of offspring to polish
    },
    PureGa {
        w_dv:  f64,
        w_tof: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunConfig {
    pub population_size:  usize,
    pub max_generations:  usize,
    pub algorithm:        AlgorithmVariant,
    pub nsga2:            Nsga2Config,
    pub eval:             EvaluatorConfig,
    pub seed:             Option<u64>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            population_size: 100,
            max_generations: 200,
            algorithm:       AlgorithmVariant::Nsga2Memetic { memetic_fraction: 0.1 },
            nsga2:           Nsga2Config::default(),
            eval:            EvaluatorConfig::default(),
            seed:            None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationUpdate {
    pub run_id:           Uuid,
    pub generation:       usize,
    pub elapsed_ms:       u64,
    pub algorithm:        String,
    pub stats:            PopulationStats,
    pub pareto_front:     ParetoFront,
    pub new_trajectories: Vec<Trajectory>,
    pub population_sample: Vec<Trajectory>,
}

/// Callback invoked after each generation with the update payload.
pub type GenerationCallback = Box<dyn Fn(GenerationUpdate) + Send + Sync>;

/// Run the full optimization loop.  Calls `on_generation` after each generation.
/// Returns the final Pareto front.
pub fn run_optimization(
    run_id:        Uuid,
    cfg:           RunConfig,
    cancel:        tokio_util::sync::CancellationToken,
    on_generation: GenerationCallback,
) -> ParetoFront {
    let seed = cfg.seed.unwrap_or_else(|| rand::random());
    let mut rng = SmallRng::seed_from_u64(seed);

    let mut population = Population::random(cfg.population_size, &mut rng);

    let mem_cfg    = MemeticConfig::default();
    let start_time = std::time::Instant::now();
    let mut prev_front_ids: HashSet<Uuid> = HashSet::new();
    let mut final_front = ParetoFront::default();

    let algorithm_str = match &cfg.algorithm {
        AlgorithmVariant::Nsga2            => "nsga2",
        AlgorithmVariant::Nsga2Memetic { .. } => "nsga2_memetic",
        AlgorithmVariant::PureGa { .. }    => "pure_ga",
    }.to_string();

    for gen in 0..cfg.max_generations {
        if cancel.is_cancelled() { break; }

        let gen_seed = seed.wrapping_add(gen as u64);

        // Optional memetic polishing before offspring evaluation
        if let AlgorithmVariant::Nsga2Memetic { memetic_fraction } = cfg.algorithm {
            apply_memetic(&mut population.individuals, &cfg.eval, &mem_cfg, memetic_fraction);
        }

        let mut result: GenerationResult = step_generation(
            &mut population,
            &cfg.eval,
            &cfg.nsga2,
            &prev_front_ids,
            gen_seed,
        );

        // For PureGA: re-sort by weighted sum objective instead of Pareto rank
        if let AlgorithmVariant::PureGa { w_dv, w_tof } = cfg.algorithm {
            apply_pure_ga_ranking(&mut population.individuals, w_dv, w_tof);
            // Override pareto front stats with the single-objective best
            result.stats.front0_size = 1;
        }

        // Track which trajectories were already sent
        for traj in &result.pareto_front.trajectories {
            prev_front_ids.insert(traj.id);
        }

        final_front = result.pareto_front.clone();

        let update = GenerationUpdate {
            run_id,
            generation:        gen + 1,
            elapsed_ms:        start_time.elapsed().as_millis() as u64,
            algorithm:         algorithm_str.clone(),
            stats:             result.stats,
            pareto_front:      result.pareto_front,
            new_trajectories:  result.new_trajectories,
            population_sample: result.sample,
        };

        (on_generation)(update);
    }

    final_front
}

fn apply_memetic(
    individuals:      &mut Vec<Individual>,
    eval_cfg:         &EvaluatorConfig,
    mem_cfg:          &MemeticConfig,
    memetic_fraction: f64,
) {
    let n_polish = ((individuals.len() as f64) * memetic_fraction).ceil() as usize;

    // Find the ideal point (best known objectives)
    let ideal_dv  = individuals.iter().filter_map(|i| i.objectives.map(|o| o[0])).fold(f64::MAX, f64::min);
    let ideal_tof = individuals.iter().filter_map(|i| i.objectives.map(|o| o[1])).fold(f64::MAX, f64::min);
    let ideal = [
        if ideal_dv  == f64::MAX { 0.0 } else { ideal_dv },
        if ideal_tof == f64::MAX { 0.0 } else { ideal_tof },
    ];

    // Sort by rank (ascending) to polish the best individuals first
    let mut indices: Vec<usize> = (0..individuals.len()).collect();
    indices.sort_by_key(|&i| individuals[i].rank);

    for &idx in indices.iter().take(n_polish) {
        // Assign Chebyshev weights based on individual's position relative to ideal
        let weights = if let Some(obj) = individuals[idx].objectives {
            let d_dv  = (obj[0] - ideal[0]).abs().max(1e-12);
            let d_tof = (obj[1] - ideal[1]).abs().max(1e-12);
            let total = d_dv + d_tof;
            [d_tof / total, d_dv / total] // inverse: emphasize worse dimension
        } else {
            [0.5, 0.5]
        };

        polish(&mut individuals[idx], eval_cfg, mem_cfg, ideal, weights);
    }
}

fn apply_pure_ga_ranking(individuals: &mut Vec<Individual>, w_dv: f64, w_tof: f64) {
    // Scalarize and set rank = position in sorted order
    let total_w = w_dv + w_tof;
    let w_dv    = w_dv / total_w;
    let w_tof   = w_tof / total_w;

    // Normalize objectives across population
    let max_dv  = individuals.iter().filter_map(|i| i.objectives.map(|o| o[0])).fold(0.0f64, f64::max).max(1.0);
    let max_tof = individuals.iter().filter_map(|i| i.objectives.map(|o| o[1])).fold(0.0f64, f64::max).max(1.0);

    let mut scores: Vec<(usize, f64)> = individuals
        .iter()
        .enumerate()
        .map(|(i, ind)| {
            let score = ind.objectives.map(|o| {
                w_dv * o[0] / max_dv + w_tof * o[1] / max_tof
            }).unwrap_or(f64::MAX);
            (i, score)
        })
        .collect();

    scores.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    for (rank, (idx, _)) in scores.iter().enumerate() {
        individuals[*idx].rank = rank;
        individuals[*idx].crowding = 1.0 / (rank + 1) as f64; // pseudo-crowding
    }
}
