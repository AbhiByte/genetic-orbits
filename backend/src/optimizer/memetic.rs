use crate::trajectory::{
    evaluator::{evaluate, EvaluatorConfig},
    individual::Individual,
};

#[derive(Debug, Clone)]
pub struct MemeticConfig {
    pub max_iters:  usize,
    pub step_size:  f64,  // finite-difference step
    pub lr:         f64,  // gradient descent learning rate
}

impl Default for MemeticConfig {
    fn default() -> Self {
        Self {
            max_iters: 30,
            step_size: 1e-5,
            lr:        1e-3,
        }
    }
}

/// Scalarize two objectives into a single value for gradient descent.
/// Uses Chebyshev scalarization: max(w0*|f0-z0|, w1*|f1-z1|).
fn scalarize(objectives: [f64; 2], ideal: [f64; 2], weights: [f64; 2]) -> f64 {
    let d0 = weights[0] * (objectives[0] - ideal[0]).abs();
    let d1 = weights[1] * (objectives[1] - ideal[1]).abs();
    d0.max(d1)
}

/// Polish a single individual using finite-difference steepest descent.
///
/// Only the burn magnitude and direction genes are adjusted (genes 1-3 and 5-7).
/// Time genes (0, 4, 8) are left untouched to avoid integrator instability.
///
/// `ideal`: current best known [dv_kms, tof_days] — used as reference in scalarization.
/// `weights`: Chebyshev weights — set based on where this individual sits in objective space.
pub fn polish(
    ind:     &mut Individual,
    eval_cfg: &EvaluatorConfig,
    mem_cfg:  &MemeticConfig,
    ideal:    [f64; 2],
    weights:  [f64; 2],
) {
    // Indices of genes we allow the local search to perturb (burn mag + direction).
    const ACTIVE_GENES: [usize; 6] = [1, 2, 3, 5, 6, 7];

    // Evaluate baseline
    let base = evaluate(ind, eval_cfg, false);
    let mut f_base = scalarize([base.total_dv_kms, base.tof_days], ideal, weights);

    for _iter in 0..mem_cfg.max_iters {
        let mut gradient = [0.0f64; 9];

        for &gi in &ACTIVE_GENES {
            let orig = ind.genes[gi];
            ind.genes[gi] = orig + mem_cfg.step_size;
            ind.clamp_to_bounds();
            let r = evaluate(ind, eval_cfg, false);
            let f_plus = scalarize([r.total_dv_kms, r.tof_days], ideal, weights);
            gradient[gi] = (f_plus - f_base) / mem_cfg.step_size;
            ind.genes[gi] = orig;
        }
        ind.clamp_to_bounds();

        // Gradient norm check
        let g_norm: f64 = ACTIVE_GENES.iter().map(|&i| gradient[i].powi(2)).sum::<f64>().sqrt();
        if g_norm < 1e-8 { break; }

        // Take a gradient step
        for &gi in &ACTIVE_GENES {
            ind.genes[gi] -= mem_cfg.lr * gradient[gi] / g_norm.max(1.0);
        }
        ind.clamp_to_bounds();

        // Re-evaluate
        let r = evaluate(ind, eval_cfg, false);
        let f_new = scalarize([r.total_dv_kms, r.tof_days], ideal, weights);

        // Update if improvement
        if f_new < f_base {
            f_base = f_new;
            ind.objectives = Some([r.total_dv_kms, r.tof_days]);
            ind.feasible   = r.feasible;
        }
    }
}
