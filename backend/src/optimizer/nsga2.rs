use rand::{Rng, SeedableRng};
use rand::rngs::SmallRng;
use rayon::prelude::*;

use crate::trajectory::{
    evaluator::{evaluate, EvaluatorConfig},
    individual::Individual,
    trajectory::Trajectory,
};

use super::{
    operators::{polynomial_mutation, sbx_crossover, tournament_select},
    pareto::{crowding_distance, fast_non_dominated_sort, ParetoFront},
    population::{Population, PopulationStats},
};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Nsga2Config {
    pub crossover_rate:   f64,
    pub eta_c:            f64,
    pub eta_m:            f64,
    pub mutation_rate_pm: f64,  // per-gene mutation probability
    pub store_trajectory_frac: f64, // fraction of rank-0 to store full paths
}

impl Default for Nsga2Config {
    fn default() -> Self {
        Self {
            crossover_rate:        0.9,
            eta_c:                 20.0,
            eta_m:                 20.0,
            mutation_rate_pm:      1.0 / 9.0,
            store_trajectory_frac: 0.2,
        }
    }
}

pub struct GenerationResult {
    pub stats:           PopulationStats,
    pub pareto_front:    ParetoFront,
    pub new_trajectories: Vec<Trajectory>,
    pub sample:          Vec<Trajectory>,
}

/// Run one NSGA-II generation.  Mutates `population` in-place.
pub fn step_generation(
    population:    &mut Population,
    eval_cfg:      &EvaluatorConfig,
    nsga2_cfg:     &Nsga2Config,
    prev_front_ids: &std::collections::HashSet<uuid::Uuid>,
    seed:          u64,
) -> GenerationResult {
    // ── 1. Evaluate unevaluated individuals in parallel ──────────────────────
    evaluate_parallel(&mut population.individuals, eval_cfg);

    // ── 2. Non-dominated sort + crowding on current population ───────────────
    assign_ranks_and_crowding(&mut population.individuals);

    // ── 3. Generate offspring ─────────────────────────────────────────────────
    let mut offspring = generate_offspring(population, nsga2_cfg, seed);

    // ── 4. Evaluate offspring ────────────────────────────────────────────────
    evaluate_parallel(&mut offspring, eval_cfg);

    // ── 5. Combine P + Q, sort, fill new population ──────────────────────────
    let n = population.individuals.len();
    let mut combined = population.individuals.clone();
    combined.extend(offspring);
    assign_ranks_and_crowding(&mut combined);

    // Fill next generation: take fronts greedily
    let objectives: Vec<[f64; 2]> = combined
        .iter()
        .map(|ind| ind.objectives.unwrap_or([f64::MAX, f64::MAX]))
        .collect();
    let fronts = fast_non_dominated_sort(&objectives);

    let mut new_pop: Vec<Individual> = Vec::with_capacity(n);
    'outer: for front_indices in &fronts {
        if new_pop.len() + front_indices.len() <= n {
            for &idx in front_indices {
                new_pop.push(combined[idx].clone());
            }
        } else {
            // Partial front: sort by crowding distance descending
            let dists = crowding_distance(front_indices, &objectives);
            let mut ranked: Vec<(usize, f64)> = front_indices.iter().copied().zip(dists).collect();
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            let needed = n - new_pop.len();
            for (idx, _) in ranked.into_iter().take(needed) {
                new_pop.push(combined[idx].clone());
            }
            break 'outer;
        }
    }

    population.individuals = new_pop;
    population.generation += 1;

    // ── 6. Build Pareto front output ─────────────────────────────────────────
    let rank0: Vec<Individual> = population.individuals.iter().filter(|i| i.rank == 0).cloned().collect();

    // Store trajectories for new rank-0 individuals
    let mut new_trajectories: Vec<Trajectory> = Vec::new();
    let mut all_front_trajectories: Vec<Trajectory> = Vec::new();

    let store_count = (rank0.len() as f64 * nsga2_cfg.store_trajectory_frac).ceil() as usize;
    for (i, ind) in rank0.iter().enumerate() {
        let r = evaluate(ind, eval_cfg, true);
        if let Some(mut traj) = r.trajectory {
            traj.rank = ind.rank;
            if i < store_count && !prev_front_ids.contains(&traj.id) {
                new_trajectories.push(traj.clone());
            }
            all_front_trajectories.push(traj);
        }
    }

    // Population sample: up to 50 random non-front trajectories
    let sample = build_population_sample(&population.individuals, eval_cfg, 50);

    let mut pareto_front = ParetoFront::default();
    pareto_front.update(rank0, all_front_trajectories, population.generation);

    let stats = population.compute_stats(pareto_front.hypervolume);

    GenerationResult { stats, pareto_front, new_trajectories, sample }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn evaluate_parallel(individuals: &mut Vec<Individual>, cfg: &EvaluatorConfig) {
    individuals
        .par_iter_mut()
        .filter(|ind| ind.objectives.is_none())
        .for_each(|ind| {
            let r = evaluate(ind, cfg, false);
            ind.objectives = Some([r.total_dv_kms, r.tof_days]);
            ind.feasible   = r.feasible;
        });
}

fn assign_ranks_and_crowding(individuals: &mut Vec<Individual>) {
    let objectives: Vec<[f64; 2]> = individuals
        .iter()
        .map(|i| i.objectives.unwrap_or([f64::MAX, f64::MAX]))
        .collect();

    let fronts = fast_non_dominated_sort(&objectives);

    for (rank, front_indices) in fronts.iter().enumerate() {
        for &idx in front_indices {
            individuals[idx].rank = rank;
        }
        let dists = crowding_distance(front_indices, &objectives);
        for (&idx, d) in front_indices.iter().zip(dists.iter()) {
            individuals[idx].crowding = *d;
        }
    }
}

fn generate_offspring(
    population: &Population,
    cfg:        &Nsga2Config,
    seed:       u64,
) -> Vec<Individual> {
    let n = population.individuals.len();
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut offspring = Vec::with_capacity(n);

    while offspring.len() < n {
        let p1_idx = tournament_select(&population.individuals, &mut rng);
        let p2_idx = tournament_select(&population.individuals, &mut rng);

        let (mut c1, mut c2) = if rng.gen::<f64>() < cfg.crossover_rate {
            sbx_crossover(
                &population.individuals[p1_idx],
                &population.individuals[p2_idx],
                cfg.eta_c,
                &mut rng,
            )
        } else {
            (
                population.individuals[p1_idx].clone(),
                population.individuals[p2_idx].clone(),
            )
        };

        polynomial_mutation(&mut c1, cfg.eta_m, cfg.mutation_rate_pm, &mut rng);
        polynomial_mutation(&mut c2, cfg.eta_m, cfg.mutation_rate_pm, &mut rng);

        // Reset objectives so they are re-evaluated
        c1.objectives = None;
        c2.objectives = None;

        offspring.push(c1);
        if offspring.len() < n {
            offspring.push(c2);
        }
    }

    offspring
}

fn build_population_sample(
    individuals: &[Individual],
    cfg:         &EvaluatorConfig,
    max_n:       usize,
) -> Vec<Trajectory> {
    // Sample up to `max_n` evaluated individuals across all ranks
    let step = (individuals.len() / max_n.min(individuals.len())).max(1);
    individuals
        .iter()
        .step_by(step)
        .take(max_n)
        .filter(|i| i.objectives.is_some())
        .filter_map(|ind| {
            let r = evaluate(ind, cfg, true);
            r.trajectory.map(|mut t| { t.rank = ind.rank; t })
        })
        .collect()
}
