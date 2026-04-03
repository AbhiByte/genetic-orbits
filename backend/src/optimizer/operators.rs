use rand::Rng;

use crate::trajectory::individual::{Individual, GENE_BOUNDS};

/// Simulated Binary Crossover (SBX).
///
/// `eta_c`: distribution index. Higher values keep offspring near parents.
/// Default: 20.0
pub fn sbx_crossover(
    p1:    &Individual,
    p2:    &Individual,
    eta_c: f64,
    rng:   &mut impl Rng,
) -> (Individual, Individual) {
    let mut c1_genes = p1.genes;
    let mut c2_genes = p2.genes;

    for i in 0..9 {
        // Only cross if parents differ meaningfully
        if (p1.genes[i] - p2.genes[i]).abs() < 1e-14 { continue; }

        let (lo, hi) = GENE_BOUNDS[i];
        let u: f64 = rng.gen();
        let beta_q = sbx_beta(u, eta_c);

        let (u1, u2) = if p1.genes[i] < p2.genes[i] {
            (p1.genes[i], p2.genes[i])
        } else {
            (p2.genes[i], p1.genes[i])
        };

        c1_genes[i] = 0.5 * ((1.0 + beta_q) * u1 + (1.0 - beta_q) * u2);
        c2_genes[i] = 0.5 * ((1.0 - beta_q) * u1 + (1.0 + beta_q) * u2);

        c1_genes[i] = c1_genes[i].clamp(lo, hi);
        c2_genes[i] = c2_genes[i].clamp(lo, hi);
    }

    (Individual::new(c1_genes), Individual::new(c2_genes))
}

/// Polynomial mutation.
///
/// `eta_m`: distribution index (default 20.0).
/// `p_m`:   per-gene mutation probability (default 1/9).
pub fn polynomial_mutation(ind: &mut Individual, eta_m: f64, p_m: f64, rng: &mut impl Rng) {
    for i in 0..9 {
        if rng.gen::<f64>() > p_m { continue; }

        let (lo, hi) = GENE_BOUNDS[i];
        let x   = ind.genes[i];
        let u: f64 = rng.gen();
        let delta_max = hi - lo;

        let delta = if u < 0.5 {
            let bl = (x - lo) / delta_max;
            let val = 2.0 * u + (1.0 - 2.0 * u) * (1.0 - bl).powf(eta_m + 1.0);
            val.powf(1.0 / (eta_m + 1.0)) - 1.0
        } else {
            let bu = (hi - x) / delta_max;
            let val = 2.0 * (1.0 - u) + 2.0 * (u - 0.5) * (1.0 - bu).powf(eta_m + 1.0);
            1.0 - val.powf(1.0 / (eta_m + 1.0))
        };

        ind.genes[i] = (x + delta * delta_max).clamp(lo, hi);
    }
}

fn sbx_beta(u: f64, eta: f64) -> f64 {
    if u <= 0.5 {
        (2.0 * u).powf(1.0 / (eta + 1.0))
    } else {
        (1.0 / (2.0 * (1.0 - u))).powf(1.0 / (eta + 1.0))
    }
}

/// Binary tournament selection.
/// Returns the index of the winner from two random competitors.
/// NSGA-II selection: prefer lower rank, break ties by higher crowding distance.
pub fn tournament_select(
    population: &[Individual],
    rng:        &mut impl Rng,
) -> usize {
    let n = population.len();
    let a = rng.gen_range(0..n);
    let b = rng.gen_range(0..n);
    nsga2_compare(&population[a], &population[b], a, b)
}

/// NSGA-II comparison operator: lower rank wins; equal rank → higher crowding wins.
fn nsga2_compare(a: &Individual, b: &Individual, idx_a: usize, idx_b: usize) -> usize {
    if a.rank < b.rank { return idx_a; }
    if b.rank < a.rank { return idx_b; }
    if a.crowding > b.crowding { idx_a } else { idx_b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::SmallRng;

    fn test_ind(v: f64) -> Individual {
        Individual::new([v; 9])
    }

    #[test]
    fn sbx_offspring_in_bounds() {
        let mut rng = SmallRng::seed_from_u64(42);
        let p1 = test_ind(0.5);
        let p2 = test_ind(2.0);
        for _ in 0..100 {
            let (c1, c2) = sbx_crossover(&p1, &p2, 20.0, &mut rng);
            for i in 0..9 {
                let (lo, hi) = GENE_BOUNDS[i];
                assert!(c1.genes[i] >= lo && c1.genes[i] <= hi, "c1 gene {} out of bounds", i);
                assert!(c2.genes[i] >= lo && c2.genes[i] <= hi, "c2 gene {} out of bounds", i);
            }
        }
    }

    #[test]
    fn mutation_stays_in_bounds() {
        let mut rng = SmallRng::seed_from_u64(99);
        for _ in 0..200 {
            let mut ind = test_ind(1.5);
            polynomial_mutation(&mut ind, 20.0, 1.0, &mut rng); // force all genes mutated
            for i in 0..9 {
                let (lo, hi) = GENE_BOUNDS[i];
                assert!(
                    ind.genes[i] >= lo && ind.genes[i] <= hi,
                    "gene {} = {} outside [{}, {}]",
                    i, ind.genes[i], lo, hi
                );
            }
        }
    }
}
