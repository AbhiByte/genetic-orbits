use nalgebra::{Vector3, Vector6};

use super::constants::MU;

/// State vector in the CR3BP synodic (rotating) reference frame.
/// Units are nondimensionalized: length in L*, time in T*, velocity in V*.
///
/// Layout: [x, y, z, vx, vy, vz]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State6DOF(pub Vector6<f64>);

impl State6DOF {
    pub fn new(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) -> Self {
        Self(Vector6::new(x, y, z, vx, vy, vz))
    }

    pub fn position(&self) -> Vector3<f64> {
        self.0.fixed_rows::<3>(0).into()
    }

    pub fn velocity(&self) -> Vector3<f64> {
        self.0.fixed_rows::<3>(3).into()
    }

    pub fn with_velocity_delta(&self, dv: Vector3<f64>) -> Self {
        let mut s = *self;
        s.0[3] += dv[0];
        s.0[4] += dv[1];
        s.0[5] += dv[2];
        s
    }

    /// CR3BP equations of motion in the rotating frame.
    /// Returns ṡ = [vx, vy, vz, ax, ay, az].
    /// The Coriolis and centrifugal terms are included.
    pub fn derivatives(&self) -> Vector6<f64> {
        let x  = self.0[0];
        let y  = self.0[1];
        let z  = self.0[2];
        let vx = self.0[3];
        let vy = self.0[4];
        let vz = self.0[5];

        let mu = MU;
        let mu1 = 1.0 - mu;

        // Distance to primary (Earth) at (-μ, 0, 0)
        let r1 = ((x + mu).powi(2) + y * y + z * z).sqrt();
        // Distance to secondary (Moon) at (1-μ, 0, 0)
        let r2 = ((x - mu1).powi(2) + y * y + z * z).sqrt();

        let r1_3 = r1.powi(3);
        let r2_3 = r2.powi(3);

        let ax = x - mu1 * (x + mu) / r1_3 - mu * (x - mu1) / r2_3 + 2.0 * vy;
        let ay = y - mu1 * y / r1_3 - mu * y / r2_3 - 2.0 * vx;
        let az = -mu1 * z / r1_3 - mu * z / r2_3;

        Vector6::new(vx, vy, vz, ax, ay, az)
    }

    /// Jacobi constant C = 2·Ω - v² where Ω = ½(x²+y²) + (1-μ)/r1 + μ/r2.
    /// This is conserved along any free-flight trajectory (no burns).
    pub fn jacobi_constant(&self) -> f64 {
        let x  = self.0[0];
        let y  = self.0[1];
        let z  = self.0[2];
        let vx = self.0[3];
        let vy = self.0[4];
        let vz = self.0[5];

        let mu = MU;
        let mu1 = 1.0 - mu;

        let r1 = ((x + mu).powi(2) + y * y + z * z).sqrt();
        let r2 = ((x - mu1).powi(2) + y * y + z * z).sqrt();

        let omega = 0.5 * (x * x + y * y) + mu1 / r1 + mu / r2;
        let v2 = vx * vx + vy * vy + vz * vz;

        2.0 * omega - v2
    }

    /// Distance from Earth center (nondim).
    pub fn r_earth(&self) -> f64 {
        let x = self.0[0];
        let y = self.0[1];
        let z = self.0[2];
        ((x + MU).powi(2) + y * y + z * z).sqrt()
    }

    /// Distance from Moon center (nondim).
    pub fn r_moon(&self) -> f64 {
        let x  = self.0[0];
        let y  = self.0[1];
        let z  = self.0[2];
        let mu1 = 1.0 - MU;
        ((x - mu1).powi(2) + y * y + z * z).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::constants::{LEO_RADIUS_ND, MU};
    use crate::physics::integrator::{integrate, IntegratorConfig, IntegrationMethod};

    /// Circular orbit in the CR3BP rotating frame: a spacecraft in a circular
    /// orbit around Earth (in the inertial frame) maps to a specific velocity
    /// in the rotating frame. We verify the Jacobi constant is conserved over
    /// one full orbit period.
    #[test]
    fn jacobi_constant_conserved() {
        // Circular LEO orbit in the rotating frame.
        // Earth at (-μ,0,0); spacecraft at x = r - μ from barycenter.
        // v_rot = v_inertial - Ω×r = v_circ*(0,1,0) - (0, r-μ, 0) = (0, v_circ-(r-μ), 0)
        let r  = LEO_RADIUS_ND;
        let x  = r - MU;
        let v_circ      = ((1.0 - MU) / r).sqrt();
        let vy_rotating = v_circ - x; // v_circ - (r - μ)
        let s0 = State6DOF::new(x, 0.0, 0.0, 0.0, vy_rotating, 0.0);
        let c0 = s0.jacobi_constant();

        // Integrate for one LEO period with adaptive RK45
        let t_period = 2.0 * std::f64::consts::PI * r.powi(3).sqrt() / (1.0 - MU).sqrt();
        let cfg = IntegratorConfig {
            method:  IntegrationMethod::Rk45Adaptive,
            tol_abs: 1e-11,
            tol_rel: 1e-11,
            t_max:   t_period * 1.01,
            ..Default::default()
        };

        let result = integrate(s0, 0.0, t_period, &[], &cfg);
        let c_final = result.states.last().unwrap().1.jacobi_constant();

        assert!(
            (c_final - c0).abs() < 1e-7,
            "Jacobi constant drifted: Δ = {:.2e}",
            (c_final - c0).abs()
        );
    }
}
