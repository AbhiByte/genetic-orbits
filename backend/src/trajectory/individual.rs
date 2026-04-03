use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

/// Gene bounds as (min, max) pairs.
/// Index mapping:
///   0: t_depart     [0, 5]       nondim time
///   1: dv1_mag      [0, 3]       nondim Δv (= km/s / V*)
///   2: dv1_theta    [0, 2π]      in-plane angle (rad)
///   3: dv1_phi      [-π/2, π/2]  out-of-plane elevation (rad)
///   4: dt_maneuver  [0.05, 0.95] fraction of flight time for MCC
///   5: dv2_mag      [0, 1]       mid-course correction Δv
///   6: dv2_theta    [0, 2π]
///   7: dv2_phi      [-π/2, π/2]
///   8: tof          [0.5, 12]    time-of-flight (nondim)
pub const GENE_BOUNDS: [(f64, f64); 9] = [
    (0.0, 5.0),                                       // 0: t_depart
    (0.0, 3.0),                                       // 1: dv1_mag
    (0.0, 2.0 * std::f64::consts::PI),                // 2: dv1_theta
    (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2), // 3: dv1_phi
    (0.05, 0.95),                                     // 4: dt_maneuver (fraction of ToF)
    (0.0, 1.0),                                       // 5: dv2_mag
    (0.0, 2.0 * std::f64::consts::PI),                // 6: dv2_theta
    (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2), // 7: dv2_phi
    (0.5, 12.0),                                      // 8: tof
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Individual {
    pub genes:      [f64; 9],
    /// [total_dv_km_s, tof_days] — None if unevaluated.
    pub objectives: Option<[f64; 2]>,
    pub rank:       usize,
    pub crowding:   f64,
    pub feasible:   bool,
}

impl Individual {
    pub fn new(genes: [f64; 9]) -> Self {
        Self {
            genes,
            objectives: None,
            rank: usize::MAX,
            crowding: 0.0,
            feasible: false,
        }
    }

    /// t_depart in nondim time units.
    pub fn t_depart(&self) -> f64 { self.genes[0] }

    /// t_arrival = t_depart + tof.
    pub fn t_arrival(&self) -> f64 { self.genes[0] + self.genes[8] }

    /// Time-of-flight in nondim time units.
    pub fn tof(&self) -> f64 { self.genes[8] }

    /// Time of mid-course maneuver.
    pub fn t_maneuver(&self) -> f64 {
        self.genes[0] + self.genes[4] * self.genes[8]
    }

    /// Decode a burn from (mag, theta, phi) spherical coordinates.
    pub fn decode_burn(mag: f64, theta: f64, phi: f64) -> Vector3<f64> {
        let vx = mag * phi.cos() * theta.cos();
        let vy = mag * phi.cos() * theta.sin();
        let vz = mag * phi.sin();
        Vector3::new(vx, vy, vz)
    }

    /// TLI (trans-lunar injection) burn vector in rotating frame.
    pub fn burn1(&self) -> Vector3<f64> {
        Self::decode_burn(self.genes[1], self.genes[2], self.genes[3])
    }

    /// Mid-course correction burn vector.
    pub fn burn2(&self) -> Vector3<f64> {
        Self::decode_burn(self.genes[5], self.genes[6], self.genes[7])
    }

    /// Total Δv magnitude in nondim units (burn1 + burn2; insertion burn not included here).
    pub fn total_burn_nd(&self) -> f64 {
        self.genes[1] + self.genes[5]
    }

    /// Clamp all genes to their declared bounds.
    pub fn clamp_to_bounds(&mut self) {
        for (i, gene) in self.genes.iter_mut().enumerate() {
            let (lo, hi) = GENE_BOUNDS[i];
            *gene = gene.clamp(lo, hi);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_burn_unit_vector() {
        // Along +x axis: theta=0, phi=0, mag=1
        let b = Individual::decode_burn(1.0, 0.0, 0.0);
        assert!((b[0] - 1.0).abs() < 1e-12);
        assert!(b[1].abs() < 1e-12);
        assert!(b[2].abs() < 1e-12);
    }

    #[test]
    fn decode_burn_magnitude_preserved() {
        let mag = 2.5;
        let b = Individual::decode_burn(mag, 1.2, 0.4);
        assert!((b.norm() - mag).abs() < 1e-12);
    }
}
