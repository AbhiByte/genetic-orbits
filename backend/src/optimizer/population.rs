use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::trajectory::individual::{Individual, GENE_BOUNDS};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopulationStats {
    pub generation:      usize,
    pub pop_size:        usize,
    pub front0_size:     usize,
    pub mean_dv_kms:     f64,
    pub mean_tof_days:   f64,
    pub hypervolume:     f64,
    pub best_dv_kms:     f64,
    pub best_tof_days:   f64,
    pub feasibility_pct: f64,
}

pub struct Population {
    pub individuals: Vec<Individual>,
    pub generation:  usize,
}

impl Population {
    /// Initialize a random population of size `n`.
    pub fn random(n: usize, rng: &mut impl Rng) -> Self {
        let individuals = (0..n)
            .map(|_| {
                let mut genes = [0.0f64; 9];
                for (i, gene) in genes.iter_mut().enumerate() {
                    let (lo, hi) = GENE_BOUNDS[i];
                    *gene = rng.gen_range(lo..=hi);
                }
                Individual::new(genes)
            })
            .collect();

        Self { individuals, generation: 0 }
    }

    pub fn compute_stats(&self, hypervolume: f64) -> PopulationStats {
        let evaluated: Vec<&Individual> = self
            .individuals
            .iter()
            .filter(|i| i.objectives.is_some())
            .collect();

        let n = evaluated.len().max(1) as f64;
        let feasible_count = evaluated.iter().filter(|i| i.feasible).count();
        let front0_size    = evaluated.iter().filter(|i| i.rank == 0).count();

        let mean_dv  = evaluated.iter().filter_map(|i| i.objectives.map(|o| o[0])).sum::<f64>() / n;
        let mean_tof = evaluated.iter().filter_map(|i| i.objectives.map(|o| o[1])).sum::<f64>() / n;

        let best_dv = evaluated.iter()
            .filter(|i| i.feasible)
            .filter_map(|i| i.objectives.map(|o| o[0]))
            .fold(f64::MAX, f64::min);

        let best_tof = evaluated.iter()
            .filter(|i| i.feasible)
            .filter_map(|i| i.objectives.map(|o| o[1]))
            .fold(f64::MAX, f64::min);

        PopulationStats {
            generation:      self.generation,
            pop_size:        self.individuals.len(),
            front0_size,
            mean_dv_kms:     mean_dv,
            mean_tof_days:   mean_tof,
            hypervolume,
            best_dv_kms:     if best_dv == f64::MAX { f64::NAN } else { best_dv },
            best_tof_days:   if best_tof == f64::MAX { f64::NAN } else { best_tof },
            feasibility_pct: feasible_count as f64 / n * 100.0,
        }
    }
}
