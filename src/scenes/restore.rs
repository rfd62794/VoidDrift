use bevy::prelude::*;
use crate::components::*;
use super::MainMenuState;
use crate::config::VisualConfig;
use crate::systems::persistence::save::SaveData;
use crate::drone::spawn::spawn_drone_ship_with_visuals;

pub fn ingame_startup_system(
    mut menu_state: ResMut<MainMenuState>,
    mut opening: ResMut<OpeningSequence>,
    mut signal_log: ResMut<SignalLog>,
    mut station_query: Query<&mut Station, (With<Station>, Without<Ship>)>,
    mut active_tab: ResMut<ActiveStationTab>,
    mut max_dispatch: ResMut<MaxDispatch>,
    opening_drone_query: Query<Entity, With<InOpeningSequence>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut commands: Commands,
    mut requests_tab: ResMut<RequestsTabState>,
    mut tutorial: ResMut<TutorialState>,
    mut pan_state: ResMut<MapPanState>,
    vcfg: Res<VisualConfig>,
) {
    // Reset tutorial for every session (new game starts clean; load path overrides below)
    *tutorial = TutorialState::default();

    if let Some(save_data) = menu_state.pending_load.take() {
        restore_save_state(
            &save_data,
            &mut opening,
            &mut signal_log,
            &mut station_query,
            &mut active_tab,
            &mut max_dispatch,
            &opening_drone_query,
            &mut commands,
            &mut requests_tab,
            &mut pan_state,
        );
        spawn_saved_drones(&save_data, &mut commands, &mut meshes, &mut materials, &vcfg);
        // Suppress all Phase 4a tutorial popups when loading an existing save
        for id in [101u32, 102, 103, 104, 105, 106] {
            tutorial.shown.insert(id);
        }
    }
    // NEW GAME PATH: opening sequence runs normally — tutorial starts empty.

    apply_dev_mode_signal(&mut menu_state, &mut signal_log);
}

/// Restores all game state from a save file. No entity spawning.
pub fn restore_save_state(
    save_data: &SaveData,
    opening: &mut OpeningSequence,
    signal_log: &mut SignalLog,
    station_query: &mut Query<&mut Station, (With<Station>, Without<Ship>)>,
    active_tab: &mut ActiveStationTab,
    max_dispatch: &mut MaxDispatch,
    opening_drone_query: &Query<Entity, With<InOpeningSequence>>,
    commands: &mut Commands,
    requests_tab: &mut RequestsTabState,
    pan_state: &mut MapPanState,
) {
    opening.phase = match save_data.opening_phase.as_str() {
        "Adrift"           => OpeningPhase::Adrift,
        "SignalIdentified" => OpeningPhase::SignalIdentified,
        "AutoPiloting"     => OpeningPhase::AutoPiloting,
        "InRange"          => OpeningPhase::InRange,
        "Docked"           => OpeningPhase::Docked,
        "Complete"         => OpeningPhase::Complete,
        _                  => OpeningPhase::Complete,
    };
    opening.timer = 0.0;

    // Reset camera focus to station on load
    pan_state.is_focused = false;

    if opening.phase == OpeningPhase::Complete {
        for ent in opening_drone_query.iter() {
            commands.entity(ent).despawn_recursive();
        }
    }

    if let Ok(mut station) = station_query.get_single_mut() {
        station.online               = save_data.station_online;
        station.iron_reserves        = save_data.iron;
        station.iron_ingots          = save_data.iron_ingots;
        station.tungsten_reserves    = save_data.tungsten;
        station.tungsten_ingots      = save_data.tungsten_ingots;
        station.nickel_reserves      = save_data.nickel;
        station.nickel_ingots        = save_data.nickel_ingots;
        station.aluminum_reserves    = save_data.aluminum;
        station.aluminum_ingots      = save_data.aluminum_ingots;
        station.aluminum_canisters   = save_data.aluminum_canisters;
        station.hull_plate_reserves  = save_data.hull_plates;
        station.thruster_reserves    = save_data.thruster_reserves;
        station.ai_cores             = save_data.ai_cores;
        station.repair_progress      = save_data.repair_progress;
        station.drone_build_progress = save_data.drone_build_progress;
        station.power_multiplier     = if save_data.power_multiplier > 0.0 { save_data.power_multiplier } else { 1.0 };
        station.max_dispatch          = if save_data.max_dispatch > 0 { save_data.max_dispatch } else { 5 };
        max_dispatch.0 = station.max_dispatch;
    }

    *active_tab = match save_data.active_tab.as_str() {
        "Cargo"      => ActiveStationTab::Cargo,
        "Production" => ActiveStationTab::Production,
        "Requests"   => ActiveStationTab::Requests,
        "Logs"       => ActiveStationTab::Logs,
        _            => ActiveStationTab::Cargo,
    };

    requests_tab.collected_requests = save_data.collected_requests.clone();

    signal_log.fired = save_data.signal_fired_ids.iter().copied().collect();
    signal_log.entries.push_back("ECHO: SAVE LOADED SUCCESSFULLY.".to_string());
    signal_log.entries.push_back(format!("ECHO: {} RESTORED.", save_data.save_name.to_uppercase()));

    // Restore Scout Mk I automation state
    commands.insert_resource(crate::components::resources::ScoutEnabled {
        active: save_data.scout_enabled,
        unlocked: true, // Hardcoded for testing per directive
    });

    // Restore telemetry consent and session counter
    commands.insert_resource(crate::systems::telemetry::TelemetryConsent {
        opted_in: save_data.telemetry_consent,
    });
    commands.insert_resource(crate::systems::telemetry::TelemetrySessionCounter {
        sessions: save_data.telemetry_sessions,
    });
}

/// Rebuilds a drone's AutonomousAssignment from its save entry (#56).
/// Saves with an ore type restore the saved sector and ore. Older saves
/// (no ore recorded) keep the previous fallback: Iron, "Inner Ring".
pub fn restored_assignment(d: &crate::systems::persistence::save::DroneSaveData) -> Option<AutonomousAssignment> {
    let target_pos = Vec2::new(d.assignment_pos_x, d.assignment_pos_y);
    if let Some(ore_type) = d.assignment_ore.as_deref().and_then(ore_from_name) {
        return Some(AutonomousAssignment {
            target_pos,
            ore_type,
            sector_name: d.assignment_sector.clone(),
        });
    }
    if target_pos != Vec2::ZERO {
        return Some(AutonomousAssignment {
            target_pos,
            ore_type: OreDeposit::Iron,
            sector_name: "Inner Ring".to_string(),
        });
    }
    None
}

/// Spawns saved drone entities from save data using Architecture B components.
pub fn spawn_saved_drones(
    save_data: &SaveData,
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    vcfg: &VisualConfig,
) {
    let drone_count = save_data.ship_hulls as usize;
    for (i, d) in save_data.drones.iter().enumerate().take(drone_count) {
        let pos = Vec2::new(d.pos_x, d.pos_y);
        let ship_ent = spawn_drone_ship_with_visuals(commands, meshes, materials, pos, vcfg);
        if let Some(assignment) = restored_assignment(d) {
            commands.entity(ship_ent).insert(assignment);
        }
        let _ = i; // index unused
    }
    // Spawn remaining drones at station if save had more ship_hulls than saved positions
    let saved_count = save_data.drones.len().min(drone_count);
    for _ in saved_count..drone_count {
        spawn_drone_ship_with_visuals(commands, meshes, materials, crate::constants::STATION_POS, vcfg);
    }
}

/// Writes developer mode signal log entries (once per session).
pub fn apply_dev_mode_signal(menu_state: &mut MainMenuState, signal_log: &mut SignalLog) {
    if menu_state.developer_mode && !menu_state.dev_mode_signal_fired {
        signal_log.entries.push_back("ECHO: DEVELOPER MODE ENABLED.".to_string());
        signal_log.entries.push_back("ECHO: STAGE SAVES NOW ACCESSIBLE.".to_string());
        menu_state.dev_mode_signal_fired = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::persistence::save::DroneSaveData;

    fn entry(sector: &str, ore: Option<&str>, x: f32, y: f32) -> DroneSaveData {
        DroneSaveData {
            assignment_sector: sector.to_string(),
            assignment_ore: ore.map(str::to_string),
            assignment_pos_x: x,
            assignment_pos_y: y,
            hull_forge: None,
            core_fabricator: None,
            drone_bay: None,
            pos_x: 0.0,
            pos_y: 0.0,
            heading: 0.0,
        }
    }

    // Test anchor for Issue #56: assignment survives save -> load
    #[test]
    fn test_restored_assignment_round_trip() {
        let a = restored_assignment(&entry("Middle Ring", Some("NICKEL"), 380.0, -280.0)).unwrap();
        assert_eq!(a.sector_name, "Middle Ring");
        assert_eq!(a.ore_type, OreDeposit::Nickel);
        assert_eq!(a.target_pos, Vec2::new(380.0, -280.0));
    }

    #[test]
    fn test_restored_assignment_legacy_fallback() {
        let a = restored_assignment(&entry("Unknown", None, 10.0, 0.0)).unwrap();
        assert_eq!(a.ore_type, OreDeposit::Iron);
        assert_eq!(a.sector_name, "Inner Ring");
        assert!(restored_assignment(&entry("Unknown", None, 0.0, 0.0)).is_none());
    }
}
