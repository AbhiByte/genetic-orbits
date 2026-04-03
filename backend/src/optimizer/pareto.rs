use serde::{Deserialize, Serialize};

use crate::trajectory::{individual::Individual, trajectory::Trajectory};

/// Returns true if `a` Pareto-dominates `b` (minimization of both objectives).
pub fn dominates(a: &[f64; 2], b: &[f64; 2]) -> bool {
    a[0] <= b[0] && a[1] <= b[1] && (a[0] < b[0] || a[1] < b[1])
}

/// Fast non-dominated sort of a slice of objective pairs.
/// Returns `Vec<Vec<usize>>` where `result[i]` holds the indices in front i.
pub fn fast_non_dominated_sort(objectives: &[[f64; 2]]) -> Vec<Vec<usize>> {
    let n = objectives.len();
    let mut dom_count: Vec<usize>      = vec![0; n]; // how many individuals dominate p
    let mut dom_set:   Vec<Vec<usize>> = vec![vec![]; n]; // who p dominates
    let mut fronts: Vec<Vec<usize>>    = vec![vec![]];

    for p in 0..n {
        for q in 0..n {
            if p == q { continue; }
            if dominates(&objectives[p], &objectives[q]) {
                dom_set[p].push(q);
            } else if dominates(&objectives[q], &objectives[p]) {
                dom_count[p] += 1;
            }
        }
        if dom_count[p] == 0 {
            fronts[0].push(p);
        }
    }

    let mut i = 0;
    while !fronts[i].is_empty() {
        let mut next_front = vec![];
        for &p in &fronts[i].clone() {
            for &q in &dom_set[p] {
                dom_count[q] -= 1;
                if dom_count[q] == 0 {
                    next_front.push(q);
                }
            }
        }
        i += 1;
        fronts.push(next_front);
    }
    fronts.pop(); // remove trailing empty front
    fronts
}

/// Assign crowding distances to a single front (by index into `objectives`).
/// Returns distances in the same order as `front_indices`.
pub fn crowding_distance(front_indices: &[usize], objectives: &[[f64; 2]]) -> Vec<f64> {
    let m = front_indices.len();
    if m <= 2 {
        return vec![f64::INFINITY; m];
    }
    let mut distances = vec![0.0f64; m];

    for obj_dim in 0..2 {
        // Sort front by this objective
        let mut order: Vec<usize> = (0..m).collect();
        order.sort_by(|&a, &b| {
            objectives[front_indices[a]][obj_dim]
                .partial_cmp(&objectives[front_indices[b]][obj_dim])
                .unwrap()
        });

        distances[order[0]]     = f64::INFINITY;
        distances[order[m - 1]] = f64::INFINITY;

        let f_min = objectives[front_indices[order[0]]][obj_dim];
        let f_max = objectives[front_indices[order[m - 1]]][obj_dim];
        let range = f_max - f_min;
        if range < 1e-12 { continue; }

        for k in 1..m - 1 {
            let f_next = objectives[front_indices[order[k + 1]]][obj_dim];
            let f_prev = objectives[front_indices[order[k - 1]]][obj_dim];
            distances[order[k]] += (f_next - f_prev) / range;
        }
    }

    distances
}

/// Approximate hypervolume indicator for a 2-objective minimization Pareto front.
/// Reference point should be worse than all front members on both objectives.
pub fn hypervolume_2d(front: &[[f64; 2]], reference: [f64; 2]) -> f64 {
    if front.is_empty() { return 0.0; }

    // Sort by first objective (ascending)
    let mut sorted = front.to_vec();
    sorted.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());

    let mut hv     = 0.0;
    let mut prev_x = reference[0];

    for point in sorted.iter().rev() {
        let width  = prev_x - point[0];
        let height = reference[1] - point[1];
        if width > 0.0 && height > 0.0 {
            hv += width * height;
        }
        prev_x = point[0];
    }
    hv
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParetoFront {
    pub individuals:  Vec<Individual>,
    pub trajectories: Vec<Trajectory>,
    pub generation:   usize,
    pub hypervolume:  f64,
}

impl ParetoFront {
    pub fn update(&mut self, rank0: Vec<Individual>, trajectories: Vec<Trajectory>, generation: usize) {
        // Compute hypervolume with a reference point slightly beyond current worst
        let objectives: Vec<[f64; 2]> = rank0
            .iter()
            .filter_map(|ind| ind.objectives)
            .collect();

        let ref_dv  = objectives.iter().map(|o| o[0]).fold(0.0f64, f64::max) * 1.1 + 1.0;
        let ref_tof = objectives.iter().map(|o| o[1]).fold(0.0f64, f64::max) * 1.1 + 1.0;

        self.hypervolume = hypervolume_2d(&objectives, [ref_dv, ref_tof]);
        self.individuals = rank0;
        self.trajectories = trajectories;
        self.generation  = generation;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dominance_basic() {
        assert!( dominates(&[1.0, 1.0], &[2.0, 2.0]));
        assert!( dominates(&[1.0, 2.0], &[2.0, 2.0]));
        assert!(!dominates(&[1.0, 2.0], &[1.0, 2.0])); // equal, no dominance
        assert!(!dominates(&[1.0, 3.0], &[2.0, 2.0])); // trade-off
    }

    #[test]
    fn non_dominated_sort_two_fronts() {
        // Points: A(1,4), B(2,3), C(3,2), D(4,1) on one front; E(5,5) dominated by all
        let objectives = [
            [1.0, 4.0], // A — rank 0
            [2.0, 3.0], // B — rank 0
            [3.0, 2.0], // C — rank 0
            [4.0, 1.0], // D — rank 0
            [5.0, 5.0], // E — rank 1
        ];
        let fronts = fast_non_dominated_sort(&objectives);
        assert_eq!(fronts.len(), 2);
        assert_eq!(fronts[0].len(), 4);
        assert!(fronts[1].contains(&4));
    }

    #[test]
    fn hypervolume_rectangle() {
        // Single point [1,1] with reference [3,3]: area = 2*2 = 4
        let hv = hypervolume_2d(&[[1.0, 1.0]], [3.0, 3.0]);
        assert!((hv - 4.0).abs() < 1e-10);
    }

    #[test]
    fn crowding_boundary_gets_infinity() {
        let front = [0, 1, 2, 3, 4];
        let objectives = [
            [1.0, 5.0], [2.0, 4.0], [3.0, 3.0], [4.0, 2.0], [5.0, 1.0],
        ];
        let d = crowding_distance(&front, &objectives);
        assert_eq!(d[0], f64::INFINITY);
        assert_eq!(d[4], f64::INFINITY);
        assert!(d[2] < f64::INFINITY);
    }
}
