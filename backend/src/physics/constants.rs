/// Mass ratio μ = M_moon / (M_earth + M_moon)
pub const MU: f64 = 0.012_150_585_609_624;

/// Characteristic length: Earth-Moon mean distance (km)
pub const L_STAR_KM: f64 = 384_400.0;

/// Characteristic time (s): sqrt(L*³ / G·M*)
pub const T_STAR_S: f64 = 375_190.258_484_7;

/// Characteristic velocity (km/s): L* / T*
pub const V_STAR_KMS: f64 = L_STAR_KM / T_STAR_S; // ≈ 1.02454 km/s

/// Earth's position in rotating frame: x = -μ
pub const EARTH_X: f64 = -MU;

/// Moon's position in rotating frame: x = 1 - μ
pub const MOON_X: f64 = 1.0 - MU;

/// Earth radius in nondim units (6371 km)
pub const EARTH_RADIUS_ND: f64 = 6_371.0 / L_STAR_KM;

/// Moon radius in nondim units (1737 km)
pub const MOON_RADIUS_ND: f64 = 1_737.0 / L_STAR_KM;

/// Moon sphere of influence radius (nondim) — ~66,100 km
pub const MOON_SOI_ND: f64 = 66_100.0 / L_STAR_KM;

/// Low Earth orbit altitude for parking orbit (km)
pub const LEO_ALTITUDE_KM: f64 = 200.0;

/// LEO radius in nondim units
pub const LEO_RADIUS_ND: f64 = (6_371.0 + LEO_ALTITUDE_KM) / L_STAR_KM;
