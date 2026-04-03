use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

use crate::physics::{
    constants::{EARTH_RADIUS_ND, LEO_RADIUS_ND, MOON_RADIUS_ND, MOON_SOI_ND, MU},
    integrator::{integrate, IntegratorConfig},
    state::State6DOF,
};
use crate::trajectory::{
    individual::Individual,
    trajectory::{nd_to_days, nd_to_kms, Trajectory},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatorConfig {
    pub integrator:        IntegratorConfig,
    /// Desired lunar orbit altitude for insertion (km). Converted to nondim internally.
    pub target_altitude_km: f64,
    /// Maximum samples stored per trajectory path.
    pub max_samples:       usize,
    /// Penalty applied (added to Δv) for infeasible trajectories.
    pub penalty_dv:        f64,
}

impl Default for EvaluatorConfig {
    fn default() -> Self {
        Self {
            integrator:         IntegratorConfig::default(),
            target_altitude_km: 100.0,
            max_samples:        200,
            penalty_dv:         100.0,
        }
    }
}

pub struct FitnessResult {
    pub total_dv_kms:  f64,
    pub tof_days:      f64,
    pub trajectory:    Option<Trajectory>,
    pub feasible:      bool,
}

/// Build the circular LEO parking orbit state at `t_depart`.
///
/// The spacecraft starts in a 200 km circular orbit around Earth.  In the
/// CR3BP rotating frame the Earth is at x = -μ, so we place the spacecraft
/// at distance LEO_RADIUS_ND from Earth, at a phase angle determined by
/// t_depart (the rotating frame angle advances as t_depart increases).
fn parking_orbit_state(t_depart: f64) -> State6DOF {
    let r    = LEO_RADIUS_ND;
    // Phase angle: use t_depart modulo 2π as the initial angle in the
    // rotating frame.  This gives the GA access to the full launch azimuth
    // space by varying t_depart.
    let phi  = t_depart.rem_euclid(2.0 * std::f64::consts::PI);
    let (cp, sp) = (phi.cos(), phi.sin());

    // Position: Earth-centered in rotating frame
    let x = -MU + r * cp;
    let y =       r * sp;
    let z = 0.0;

    // Circular speed in inertial frame, then converted to rotating frame.
    // v_circ_inertial = sqrt((1-μ)/r)
    // In the rotating frame: v_rot = v_inertial - Ω × r  (Ω = ẑ, |Ω|=1)
    // vx_rot = -v_circ * sin(φ) - (-y) = -v_circ*sp + y  (Ω×r has -y comp on x)
    // Actually Ω × r = ẑ × [r cp, r sp, 0] = [-r sp, r cp, 0] in inertial.
    // So v_rot = v_inertial - Ω × r_pos
    let v_circ = ((1.0 - MU) / r).sqrt();
    // Velocity in rotating frame:
    // v_inertial = v_circ * (-sin φ, cos φ, 0)
    // Ω × r = ẑ × (r cos φ, r sin φ, 0) = (-r sin φ, r cos φ, 0)
    // v_rot = v_inertial - Ω × r
    let vx_r = -v_circ * sp - (-r * sp);  // = (r - v_circ) * sin φ
    let vy_r =  v_circ * cp - r * cp;     // = (v_circ - r) * cos φ

    State6DOF::new(x, y, z, vx_r, vy_r, 0.0)
}

/// Evaluate a single individual against the CR3BP trajectory model.
pub fn evaluate(ind: &Individual, cfg: &EvaluatorConfig, store_trajectory: bool) -> FitnessResult {
    let s0        = parking_orbit_state(ind.t_depart());
    let t_depart  = ind.t_depart();
    let t_arrival = ind.t_arrival();
    let t_maneuver = ind.t_maneuver();

    let burn1 = ind.burn1();
    let burn2 = ind.burn2();

    // Burns: (time, Δv_vector)
    let burns: Vec<(f64, Vector3<f64>)> = vec![
        (t_depart,   burn1),
        (t_maneuver, burn2),
    ];

    let result = integrate(s0, t_depart, t_arrival, &burns, &cfg.integrator);

    // Check feasibility: spacecraft must reach Moon SOI at arrival.
    let final_state = result.states.last().map(|(_, s)| *s);
    let r_moon_final = final_state.map(|s| s.r_moon()).unwrap_or(f64::MAX);
    let r_earth_min  = result.states.iter().map(|(_, s)| s.r_earth()).fold(f64::MAX, f64::min);

    let reached_moon  = r_moon_final < MOON_SOI_ND;
    let no_collision  = r_earth_min > EARTH_RADIUS_ND * 1.01
        && result.states.iter().all(|(_, s)| s.r_moon() > MOON_RADIUS_ND * 1.01);
    let feasible = reached_moon && no_collision && result.converged;

    // Compute lunar orbit insertion Δv if feasible.
    let insertion_dv_nd = if feasible {
        if let Some(s_arr) = final_state {
            compute_insertion_dv(s_arr, cfg.target_altitude_km)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let raw_dv_nd    = result.total_dv + insertion_dv_nd;
    let penalty      = if feasible { 0.0 } else { cfg.penalty_dv };
    let total_dv_nd  = raw_dv_nd + penalty;

    let total_dv_kms = nd_to_kms(total_dv_nd);
    let tof_days     = nd_to_days(ind.tof());

    let trajectory = if store_trajectory && feasible {
        let burns_for_storage: Vec<(f64, Vector3<f64>)> = burns;
        Some(Trajectory::from_states(
            &result.states,
            &burns_for_storage,
            [total_dv_kms, tof_days],
            0, // rank set by NSGA-II later
            cfg.max_samples,
        ))
    } else {
        None
    };

    FitnessResult { total_dv_kms, tof_days, trajectory, feasible }
}

/// Compute the Δv required to circularize into a target lunar orbit.
///
/// The insertion burn magnitude is |v_arrival - v_circular| where v_circular
/// is the speed of a circular orbit at the spacecraft's current altitude above
/// the Moon.
fn compute_insertion_dv(state: State6DOF, target_alt_km: f64) -> f64 {
    use crate::physics::constants::L_STAR_KM;
    // Target circular orbit radius around Moon in nondim
    let moon_radius_km = 1_737.0;
    let r_target_nd    = (moon_radius_km + target_alt_km) / L_STAR_KM;

    // Speed in target circular orbit around Moon (nondim; μ_moon = MU)
    let v_target = (MU / r_target_nd).sqrt();

    // Current spacecraft speed relative to Moon
    let vel = state.velocity();
    let v_current = vel.norm(); // approximate — ignores Moon's velocity in frame

    // Δv ≈ |v_current - v_target|  (simplified, assumes collinear)
    (v_current - v_target).abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::constants::V_STAR_KMS;
    use crate::trajectory::individual::Individual;

    fn test_individual() -> Individual {
        // A plausible (not necessarily optimal) transfer:
        // depart at t=0, TLI burn ~3.2 km/s (≈ 3.1 nondim), tof ≈ 4 days
        let tof_nd = 4.0 * 86_400.0 / crate::physics::constants::T_STAR_S;
        Individual::new([
            0.0,                                      // t_depart
            3.1 / V_STAR_KMS,                         // dv1_mag
            0.0,                                      // dv1_theta (+x direction)
            0.0,                                      // dv1_phi
            0.5,                                      // dt_maneuver fraction
            0.0,                                      // dv2_mag (no MCC)
            0.0,                                      // dv2_theta
            0.0,                                      // dv2_phi
            tof_nd,                                   // tof
        ])
    }

    #[test]
    fn evaluate_returns_finite_objectives() {
        let ind = test_individual();
        let cfg = EvaluatorConfig::default();
        let result = evaluate(&ind, &cfg, false);
        assert!(result.total_dv_kms.is_finite());
        assert!(result.tof_days.is_finite());
        assert!(result.tof_days > 0.0);
    }

    #[test]
    fn infeasible_trajectory_gets_penalty() {
        // Zero burn → spacecraft stays in LEO → infeasible
        let ind = Individual::new([0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 1.0]);
        let cfg = EvaluatorConfig::default();
        let result = evaluate(&ind, &cfg, false);
        assert!(!result.feasible);
        assert!(result.total_dv_kms > cfg.penalty_dv * V_STAR_KMS * 0.5);
    }
}
