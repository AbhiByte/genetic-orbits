use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::physics::constants::{T_STAR_S, V_STAR_KMS};
use crate::physics::integrator::downsample;
use crate::physics::state::State6DOF;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub t:   f64,           // nondim time
    pub pos: [f64; 3],      // nondim position (x,y,z)
    pub vel: [f64; 3],      // nondim velocity
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurnSnapshot {
    pub t:       f64,
    pub dv:      [f64; 3],  // nondim Δv vector
    pub mag_kms: f64,        // dimensional magnitude in km/s
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trajectory {
    pub id:         Uuid,
    pub states:     Vec<StateSnapshot>,
    pub burns:      Vec<BurnSnapshot>,
    /// [total_dv_km_s, tof_days]
    pub objectives: [f64; 2],
    pub rank:       usize,
}

impl Trajectory {
    /// Build a downsampled `Trajectory` from a dense integrator history.
    /// `burns_nd` is a list of `(time_nd, dv_vector_nd)`.
    pub fn from_states(
        raw_states:  &[(f64, State6DOF)],
        burns_nd:    &[(f64, nalgebra::Vector3<f64>)],
        objectives:  [f64; 2],
        rank:        usize,
        max_samples: usize,
    ) -> Self {
        let sampled = downsample(raw_states, max_samples);

        let states = sampled
            .iter()
            .map(|(t, s)| {
                let p = s.position();
                let v = s.velocity();
                StateSnapshot {
                    t: *t,
                    pos: [p[0], p[1], p[2]],
                    vel: [v[0], v[1], v[2]],
                }
            })
            .collect();

        let burns = burns_nd
            .iter()
            .map(|(t, dv)| BurnSnapshot {
                t:       *t,
                dv:      [dv[0], dv[1], dv[2]],
                mag_kms: dv.norm() * V_STAR_KMS,
            })
            .collect();

        Trajectory {
            id: Uuid::new_v4(),
            states,
            burns,
            objectives,
            rank,
        }
    }
}

/// Convert nondim time to days.
pub fn nd_to_days(t_nd: f64) -> f64 {
    t_nd * T_STAR_S / 86_400.0
}

/// Convert nondim Δv to km/s.
pub fn nd_to_kms(dv_nd: f64) -> f64 {
    dv_nd * V_STAR_KMS
}
