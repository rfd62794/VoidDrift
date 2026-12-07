use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct RingConfig {
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub density: u32,
    pub ore_types: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct RingsConfig {
    pub inner: RingConfig,
    pub middle: RingConfig,
    pub outer: RingConfig,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ScoutConfig {
    pub orbit_speed_rad_per_sec: f32,
    pub proximity_threshold: f32,
    pub orbit_radius: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct MiningConfig {
    pub ship_speed: f32,
    pub cargo_capacity: u32,
    pub mining_rate: f32,
    pub arrival_threshold: f32,
    pub arrival_threshold_mining: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct RefineryConfig {
    pub ratio: u32,
    pub iron_time: f32,
    pub tungsten_time: f32,
    pub nickel_time: f32,
    pub aluminum_time: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ForgeConfig {
    pub hull_time: f32,
    pub thruster_time: f32,
    pub core_time: f32,
    pub aluminum_canister_time: f32,
    pub hull_plate_cost_iron: u32,
    pub thruster_cost_tungsten: u32,
    pub ai_core_cost_nickel: u32,
    pub aluminum_canister_cost_aluminum: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct DroneConfig {
    pub build_time: f32,
    pub cost_hulls: f32,
    pub cost_thrusters: f32,
    pub cost_cores: f32,
    pub max_queue: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AsteroidConfig {
    pub base_ore: f32,
    pub max_lifespan_secs: f32,
    pub respawn_timer_secs: f32,
    pub min_spawn_distance: f32,
    pub radius_iron: f32,
    pub radius_tungsten: f32,
    pub radius_nickel: f32,
    pub radius_aluminum: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct StationConfig {
    pub repair_cost: u32,
    pub rotation_speed_divisor: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct NarrativeConfig {
    pub bottle_spawn_delay: f32,
    pub signal_pause_s2: f32,
    pub signal_pause_dock_report: f32,
    pub signal_pause_complete: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct UiConfig {
    pub log_max_lines: usize,
}

#[derive(Deserialize, Clone, Debug)]
pub struct MapConfig {
    pub overview_scale: f32,
    pub strategic_scale: f32,
    pub pan_speed: f32,
    pub zoom_min: f32,
    pub zoom_max: f32,
    pub zoom_speed: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AsteroidSpawningConfig {
    /// Per-field cap. Declared but not yet read by any system (#44).
    pub max_per_field: u32,
    /// Global cap on live asteroids, copied onto Station at spawn (#44).
    pub max_active_asteroids: u32,
    pub spawn_distance_min: f32,
    pub spawn_distance_max: f32,
    pub spawn_retry_count: usize,
}

#[derive(Deserialize, Clone, Debug, bevy::prelude::Resource)]
pub struct BalanceConfig {
    pub mining: MiningConfig,
    pub refinery: RefineryConfig,
    pub forge: ForgeConfig,
    pub drone: DroneConfig,
    pub asteroid: AsteroidConfig,
    pub station: StationConfig,
    pub narrative: NarrativeConfig,
    pub ui: UiConfig,
    pub map: MapConfig,
    pub asteroid_spawning: AsteroidSpawningConfig,
    pub rings: RingsConfig,
    pub scout: ScoutConfig,
}

impl BalanceConfig {
    pub fn load() -> Self {
        let src = Self::read_toml();
        toml::from_str(src).expect("Failed to parse assets/balance.toml")
    }

    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    fn read_toml() -> &'static str {
        include_str!("../../assets/balance.toml")
    }

    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    fn read_toml() -> &'static str {
        Box::leak(
            std::fs::read_to_string("assets/balance.toml")
                .expect("Failed to read assets/balance.toml")
                .into_boxed_str(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test anchor for Issue #44: max_active_asteroids comes from balance.toml
    #[test]
    fn test_max_active_asteroids_loads_from_balance_toml() {
        let config = BalanceConfig::load();
        assert_eq!(config.asteroid_spawning.max_active_asteroids, 8);
    }

    // Test anchor for Issue #59: test_ring_config_loads_all_three_rings
    #[test]
    fn test_ring_config_loads_all_three_rings() {
        let config = BalanceConfig::load();
        
        // Confirm inner/middle/outer all deserialize with non-zero radius and density
        assert!(config.rings.inner.inner_radius > 0.0);
        assert!(config.rings.inner.outer_radius > 0.0);
        assert!(config.rings.inner.density > 0);
        assert!(!config.rings.inner.ore_types.is_empty());
        
        assert!(config.rings.middle.inner_radius > 0.0);
        assert!(config.rings.middle.outer_radius > 0.0);
        assert!(config.rings.middle.density > 0);
        assert!(!config.rings.middle.ore_types.is_empty());
        
        assert!(config.rings.outer.inner_radius > 0.0);
        assert!(config.rings.outer.outer_radius > 0.0);
        assert!(config.rings.outer.density > 0);
        assert!(!config.rings.outer.ore_types.is_empty());
    }
}
