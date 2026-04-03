use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

use super::state::State6DOF;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IntegrationMethod {
    /// Fixed-step RK4 using `dt` as the step size.
    Rk4Fixed,
    /// Adaptive Dormand-Prince RK45 with error control.
    Rk45Adaptive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegratorConfig {
    pub method:  IntegrationMethod,
    /// Fixed step size for RK4, initial step for RK45 (nondim time).
    pub dt:      f64,
    /// Maximum step size for RK45 (ignored for RK4).
    pub dt_max:  f64,
    /// Absolute tolerance for RK45 error control.
    pub tol_abs: f64,
    /// Relative tolerance for RK45 error control.
    pub tol_rel: f64,
    /// Hard stop time (nondim). Integration terminates at t_max.
    pub t_max:   f64,
}

impl Default for IntegratorConfig {
    fn default() -> Self {
        Self {
            method:  IntegrationMethod::Rk45Adaptive,
            dt:      0.001,
            dt_max:  0.05,
            tol_abs: 1e-10,
            tol_rel: 1e-10,
            t_max:   30.0,
        }
    }
}

/// Result of one integration segment.
pub struct IntegrationResult {
    /// (time, state) pairs — may be downsampled from the raw steps.
    pub states:    Vec<(f64, State6DOF)>,
    /// Sum of all |Δv| magnitudes applied during this segment (nondim).
    pub total_dv:  f64,
    /// False if t_max was hit or a body collision occurred.
    pub converged: bool,
}

/// Integrate the CR3BP from `t0` to `t_end`, applying impulse burns at the
/// specified times. Burns are `(time, Δv_vector)` in the rotating frame.
///
/// The output states are stored at every integration step (use downsample
/// separately if you need fewer points).
pub fn integrate(
    s0:    State6DOF,
    t0:    f64,
    t_end: f64,
    burns: &[(f64, Vector3<f64>)],
    cfg:   &IntegratorConfig,
) -> IntegrationResult {
    // Sort burns by time so we can process them in order.
    let mut burns_sorted: Vec<(f64, Vector3<f64>)> = burns.to_vec();
    burns_sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let mut states = Vec::with_capacity(256);
    let mut state  = s0;
    let mut t      = t0;
    let mut total_dv = 0.0;
    let mut burn_idx = 0;
    let mut converged = true;

    states.push((t, state));

    let t_stop = t_end.min(cfg.t_max);

    while t < t_stop - 1e-14 {
        // Apply any burns whose time has been reached.
        while burn_idx < burns_sorted.len() && burns_sorted[burn_idx].0 <= t + 1e-12 {
            let dv = burns_sorted[burn_idx].1;
            total_dv += dv.norm();
            state = state.with_velocity_delta(dv);
            burn_idx += 1;
        }

        // Determine next step end (don't overshoot t_stop or next burn).
        let t_next_burn = burns_sorted.get(burn_idx).map(|b| b.0).unwrap_or(t_stop);
        let t_step_end  = t_stop.min(t_next_burn);

        let (new_state, new_t, ok) = match cfg.method {
            IntegrationMethod::Rk4Fixed => {
                step_rk4(state, t, (t_step_end - t).min(cfg.dt), t_step_end)
            }
            IntegrationMethod::Rk45Adaptive => {
                step_rk45_to(state, t, t_step_end, cfg)
            }
        };

        state = new_state;
        t     = new_t;
        states.push((t, state));

        // Hard-stop on collision with Earth or Moon.
        use crate::physics::constants::{EARTH_RADIUS_ND, MOON_RADIUS_ND};
        if state.r_earth() < EARTH_RADIUS_ND || state.r_moon() < MOON_RADIUS_ND {
            converged = false;
            break;
        }

        if !ok {
            converged = false;
            break;
        }
    }

    IntegrationResult { states, total_dv, converged }
}

// ── Fixed-step RK4 ──────────────────────────────────────────────────────────

fn rk4_step(s: State6DOF, t: f64, h: f64) -> State6DOF {
    let _ = t; // autonomous system
    let k1 = s.derivatives();
    let k2 = State6DOF(s.0 + k1 * (h / 2.0)).derivatives();
    let k3 = State6DOF(s.0 + k2 * (h / 2.0)).derivatives();
    let k4 = State6DOF(s.0 + k3 * h).derivatives();
    State6DOF(s.0 + (k1 + 2.0 * k2 + 2.0 * k3 + k4) * (h / 6.0))
}

/// Advance from `t` toward `t_end` using fixed RK4 steps of size ≤ `dt`.
/// Returns (final_state, final_t, ok=true).
fn step_rk4(
    mut s:    State6DOF,
    mut t:    f64,
    dt:       f64,
    t_end:    f64,
) -> (State6DOF, f64, bool) {
    while t < t_end - 1e-14 {
        let h = dt.min(t_end - t);
        s = rk4_step(s, t, h);
        t += h;
    }
    (s, t, true)
}

// ── Adaptive RK45 (Dormand-Prince) ──────────────────────────────────────────
//
// Butcher tableau coefficients for the Dormand-Prince method.
// 4th-order solution used for stepping; 5th-order for error estimate.

const C2: f64 = 1.0 / 5.0;
const C3: f64 = 3.0 / 10.0;
const C4: f64 = 4.0 / 5.0;
const C5: f64 = 8.0 / 9.0;

const A21: f64 = 1.0 / 5.0;
const A31: f64 = 3.0 / 40.0;  const A32: f64 = 9.0 / 40.0;
const A41: f64 = 44.0 / 45.0; const A42: f64 = -56.0 / 15.0; const A43: f64 = 32.0 / 9.0;
const A51: f64 = 19372.0 / 6561.0; const A52: f64 = -25360.0 / 2187.0;
const A53: f64 = 64448.0 / 6561.0; const A54: f64 = -212.0 / 729.0;
const A61: f64 = 9017.0 / 3168.0; const A62: f64 = -355.0 / 33.0;
const A63: f64 = 46732.0 / 5247.0; const A64: f64 = 49.0 / 176.0;
const A65: f64 = -5103.0 / 18656.0;

// 5th-order weights (b)
const B1: f64 = 35.0 / 384.0;
const B3: f64 = 500.0 / 1113.0;
const B4: f64 = 125.0 / 192.0;
const B5: f64 = -2187.0 / 6784.0;
const B6: f64 = 11.0 / 84.0;

// Error coefficients e = b - b* (4th vs 5th order)
const E1: f64 = 71.0 / 57600.0;
const E3: f64 = -71.0 / 16695.0;
const E4: f64 = 71.0 / 1920.0;
const E5: f64 = -17253.0 / 339200.0;
const E6: f64 = 22.0 / 525.0;
const E7: f64 = -1.0 / 40.0;

fn dp_step(s: State6DOF, h: f64) -> (State6DOF, State6DOF) {
    let k1 = s.derivatives();
    let k2 = State6DOF(s.0 + k1 * (h * A21)).derivatives();
    let k3 = State6DOF(s.0 + k1 * (h * A31) + k2 * (h * A32)).derivatives();
    let k4 = State6DOF(s.0 + k1 * (h * A41) + k2 * (h * A42) + k3 * (h * A43)).derivatives();
    let k5 = State6DOF(s.0 + k1 * (h * A51) + k2 * (h * A52) + k3 * (h * A53) + k4 * (h * A54)).derivatives();
    let k6 = State6DOF(s.0 + k1 * (h * A61) + k2 * (h * A62) + k3 * (h * A63) + k4 * (h * A64) + k5 * (h * A65)).derivatives();

    // 5th-order solution
    let y5 = State6DOF(s.0 + (k1 * B1 + k3 * B3 + k4 * B4 + k5 * B5 + k6 * B6) * h);

    // k7 for error estimate (FSAL)
    let k7 = y5.derivatives();

    // 4th-order error term
    let err = State6DOF((k1 * E1 + k3 * E3 + k4 * E4 + k5 * E5 + k6 * E6 + k7 * E7) * h);

    (y5, err)
}

/// Advance from `t` to `t_end` using adaptive Dormand-Prince steps.
fn step_rk45_to(
    mut s:   State6DOF,
    mut t:   f64,
    t_end:   f64,
    cfg:     &IntegratorConfig,
) -> (State6DOF, f64, bool) {
    let mut h = cfg.dt.min(t_end - t);

    while t < t_end - 1e-14 {
        if h > t_end - t {
            h = t_end - t;
        }
        if h < 1e-14 {
            break;
        }

        let (y_new, err) = dp_step(s, h);

        // Compute scaled error norm
        let sc: nalgebra::Vector6<f64> = nalgebra::Vector6::from_iterator(
            s.0.iter().zip(y_new.0.iter()).map(|(yi, yn)| {
                cfg.tol_abs + cfg.tol_rel * yi.abs().max(yn.abs())
            })
        );
        let err_norm = (err.0.component_div(&sc).norm_squared() / 6.0).sqrt();

        if err_norm <= 1.0 {
            // Accept step
            s  = y_new;
            t += h;
            // PI step-size control: h_new = h * min(5, max(0.1, 0.9 * err^-0.2))
            let factor = if err_norm < 1e-10 {
                5.0
            } else {
                (0.9 * err_norm.powf(-0.2)).clamp(0.1, 5.0)
            };
            h = (h * factor).min(cfg.dt_max);
        } else {
            // Reject step, shrink
            let factor = (0.9 * err_norm.powf(-0.25)).clamp(0.1, 1.0);
            h *= factor;
        }
    }

    (s, t, true)
}

/// Downsample a dense state history to at most `n` evenly spaced points.
pub fn downsample(states: &[(f64, State6DOF)], n: usize) -> Vec<(f64, State6DOF)> {
    if states.len() <= n {
        return states.to_vec();
    }
    let step = (states.len() - 1) as f64 / (n - 1) as f64;
    (0..n)
        .map(|i| {
            let idx = ((i as f64 * step).round() as usize).min(states.len() - 1);
            states[idx]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::constants::{LEO_RADIUS_ND, MU};

    fn leo_circular_state() -> State6DOF {
        let r   = LEO_RADIUS_ND;
        let x   = r - MU; // x-position in rotating frame (Earth at -MU)
        let v_circ  = ((1.0 - MU) / r).sqrt();
        // v_rot = v_inertial - Ω×r  →  vy = v_circ - x
        let vy_rot  = v_circ - x;
        State6DOF::new(x, 0.0, 0.0, 0.0, vy_rot, 0.0)
    }

    #[test]
    fn rk4_jacobi_conserved() {
        let s0 = leo_circular_state();
        let c0 = s0.jacobi_constant();

        // Fine step needed: LEO has ω ≈ 446 rad/nondim; need h*ω < 0.05 for 1e-4 accuracy.
        let cfg = IntegratorConfig {
            method: IntegrationMethod::Rk4Fixed,
            dt: 1e-4,
            ..Default::default()
        };
        let r        = LEO_RADIUS_ND;
        let t_period = 2.0 * std::f64::consts::PI * r.powi(3).sqrt() / (1.0 - MU).sqrt();

        let result = integrate(s0, 0.0, t_period, &[], &cfg);
        let c_final = result.states.last().unwrap().1.jacobi_constant();

        assert!(
            (c_final - c0).abs() < 1e-4,
            "RK4 Jacobi drift = {:.2e} (period = {:.6})",
            (c_final - c0).abs(),
            t_period
        );
    }

    #[test]
    fn rk45_jacobi_conserved() {
        let s0 = leo_circular_state();
        let c0 = s0.jacobi_constant();

        let cfg = IntegratorConfig {
            method: IntegrationMethod::Rk45Adaptive,
            tol_abs: 1e-11,
            tol_rel: 1e-11,
            ..Default::default()
        };
        let r = LEO_RADIUS_ND;
        let t_period = 2.0 * std::f64::consts::PI * r.powi(3).sqrt() / (1.0 - MU).sqrt();

        let result = integrate(s0, 0.0, t_period, &[], &cfg);
        let c_final = result.states.last().unwrap().1.jacobi_constant();

        assert!(
            (c_final - c0).abs() < 1e-8,
            "RK45 Jacobi drift = {:.2e}",
            (c_final - c0).abs()
        );
    }

    #[test]
    fn downsample_reduces_count() {
        let states: Vec<(f64, State6DOF)> = (0..1000)
            .map(|i| (i as f64 * 0.001, leo_circular_state()))
            .collect();
        let ds = downsample(&states, 200);
        assert_eq!(ds.len(), 200);
        // First and last points preserved
        assert!((ds[0].0 - states[0].0).abs() < 1e-12);
        assert!((ds[199].0 - states[999].0).abs() < 1e-12);
    }
}
