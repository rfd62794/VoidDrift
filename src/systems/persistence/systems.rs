use bevy::prelude::*;
use crate::components::*;

use super::schema::{SaveData, SaveCategory, DroneSaveData, AutosaveEvent, SaveRequestEvent};
use super::io::{save_game, current_timestamp};
use super::SAVE_VERSION;

// Save collection and application
pub fn collect_save_data(
    name: String,
    category: SaveCategory,
    description: String,
    station: &Station,
    opening: &OpeningSequence,
    active_tab: &ActiveStationTab,
    drone_query: &Query<(&Ship, &Transform, &LastHeading, Option<&AutopilotTarget>, Option<&AutonomousAssignment>), (With<AutonomousShip>, With<Drone>)>,
    requests_tab: &RequestsTabState,
    signal_log: &SignalLog,
    time: &Res<Time>,
    telemetry_consent: &Res<crate::systems::telemetry::TelemetryConsent>,
    telemetry_session_counter: &Res<crate::systems::telemetry::TelemetrySessionCounter>,
    scout_enabled: &crate::components::resources::ScoutEnabled,
) -> SaveData {
    SaveData {
        save_version: SAVE_VERSION,
        save_name: name,
        save_category: category,
        timestamp: current_timestamp(time),
        description,
        opening_complete: opening.phase == OpeningPhase::Complete,
        opening_phase: format!("{:?}", opening.phase),
        station_online: station.online,
        iron: station.iron_reserves,
        iron_ingots: station.iron_ingots,
        tungsten: station.tungsten_reserves,
        tungsten_ingots: station.tungsten_ingots,
        nickel: station.nickel_reserves,
        nickel_ingots: station.nickel_ingots,
        aluminum: station.aluminum_reserves,
        aluminum_ingots: station.aluminum_ingots,
        aluminum_canisters: station.aluminum_canisters,
        hull_plates: station.hull_plate_reserves,
        thruster_reserves: station.thruster_reserves,
        ship_hulls: drone_query.iter().count() as f32,
        ai_cores: station.ai_cores,
        repair_progress: station.repair_progress,
        drone_build_progress: station.drone_build_progress,
        max_dispatch: station.max_dispatch,
        power_multiplier: station.power_multiplier,
        signal_fired_ids: signal_log.fired.iter().copied().collect(),
        tab_power: false, // TODO: collect from tabs resource
        tab_cargo: false, // TODO: collect from tabs resource
        tab_refinery: false, // TODO: collect from tabs resource
        tab_foundry: false, // TODO: collect from tabs resource
        tab_hangar: false, // TODO: collect from tabs resource
        drone_count: station.drone_count as u8,
        drones: drone_query.iter().map(|(_ship, transform, heading, target, assignment)| {
            drone_save_entry(
                transform.translation.truncate(),
                heading.0,
                target.map(|t| t.destination),
                assignment,
            )
        }).collect(),
        sectors_discovered: vec![], // TODO: collect from world
        active_tab: format!("{:?}", active_tab),
        drawer_state: "default".to_string(),
        collected_requests: requests_tab.collected_requests.clone(),
        telemetry_consent: telemetry_consent.opted_in,
        telemetry_sessions: telemetry_session_counter.sessions,
        unlocked_logs: vec![], // Collected from GameState resource in a future task
        scout_enabled: scout_enabled.active,
    }
}

/// Builds one drone's save entry. A drone with an AutonomousAssignment saves
/// that assignment (sector, ore, target); an idle drone keeps the old shape
/// (sector "Unknown", autopilot destination). See #56.
pub fn drone_save_entry(
    pos: Vec2,
    heading: f32,
    autopilot_destination: Option<Vec2>,
    assignment: Option<&AutonomousAssignment>,
) -> DroneSaveData {
    let (sector, ore, target) = match assignment {
        Some(a) => (
            a.sector_name.clone(),
            Some(crate::components::ore_name(&a.ore_type).to_string()),
            a.target_pos,
        ),
        None => (
            "Unknown".to_string(),
            None,
            autopilot_destination.unwrap_or(Vec2::ZERO),
        ),
    };
    DroneSaveData {
        assignment_sector: sector,
        assignment_ore: ore,
        assignment_pos_x: target.x,
        assignment_pos_y: target.y,
        hull_forge: None,
        core_fabricator: None,
        drone_bay: None,
        pos_x: pos.x,
        pos_y: pos.y,
        heading,
    }
}

// Autosave system
pub fn autosave_system(
    mut events: EventReader<AutosaveEvent>,
    station_query: Query<&Station, (With<Station>, Without<Ship>, Without<Drone>)>,
    opening: Res<OpeningSequence>,
    active_tab: Res<ActiveStationTab>,
    drone_query: Query<(&Ship, &Transform, &LastHeading, Option<&AutopilotTarget>, Option<&AutonomousAssignment>), (With<AutonomousShip>, With<Drone>)>,
    requests_tab: Res<RequestsTabState>,
    signal_log: Res<SignalLog>,
    time: Res<Time>,
    telemetry_consent: Res<crate::systems::telemetry::TelemetryConsent>,
    telemetry_session_counter: Res<crate::systems::telemetry::TelemetrySessionCounter>,
    scout_enabled: Res<crate::components::resources::ScoutEnabled>,
) {
    if let Ok(station) = station_query.get_single() {
        for _ in events.read() {
            let data = collect_save_data(
                "autosave".to_string(),
                SaveCategory::Auto,
                String::new(),
                station,
                &opening,
                &active_tab,
                &drone_query,
                &requests_tab,
                &signal_log,
                &time,
                &telemetry_consent,
                &telemetry_session_counter,
                &scout_enabled,
            );
            if let Err(e) = save_game(&data) {
                warn!("Autosave failed: {e}");
            }
        }
    }
}

// Save request system
pub fn save_request_system(
    mut events: EventReader<SaveRequestEvent>,
    station_query: Query<&Station, (With<Station>, Without<Ship>, Without<Drone>)>,
    opening: Res<OpeningSequence>,
    active_tab: Res<ActiveStationTab>,
    drone_query: Query<(&Ship, &Transform, &LastHeading, Option<&AutopilotTarget>, Option<&AutonomousAssignment>), (With<AutonomousShip>, With<Drone>)>,
    requests_tab: Res<RequestsTabState>,
    signal_log: Res<SignalLog>,
    time: Res<Time>,
    telemetry_consent: Res<crate::systems::telemetry::TelemetryConsent>,
    telemetry_session_counter: Res<crate::systems::telemetry::TelemetrySessionCounter>,
    scout_enabled: Res<crate::components::resources::ScoutEnabled>,
) {
    if let Ok(station) = station_query.get_single() {
        for event in events.read() {
            let data = collect_save_data(
                event.name.clone(),
                event.category.clone(),
                event.description.clone(),
                station,
                &opening,
                &active_tab,
                &drone_query,
                &requests_tab,
                &signal_log,
                &time,
                &telemetry_consent,
                &telemetry_session_counter,
                &scout_enabled,
            );
            
            if let Err(e) = save_game(&data) {
                error!("Save failed: {e}");
            } else {
                info!("Game saved successfully: {}", event.name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test anchor for Issue #56: assigned drone saves its real sector and ore
    #[test]
    fn test_drone_save_entry_keeps_assignment() {
        let a = AutonomousAssignment {
            target_pos: Vec2::new(-220.0, 340.0),
            ore_type: OreDeposit::Tungsten,
            sector_name: "Middle Ring".to_string(),
        };
        let d = drone_save_entry(Vec2::new(1.0, 2.0), 0.5, Some(Vec2::new(9.0, 9.0)), Some(&a));
        assert_eq!(d.assignment_sector, "Middle Ring");
        assert_eq!(d.assignment_ore.as_deref(), Some("TUNGSTEN"));
        assert_eq!((d.assignment_pos_x, d.assignment_pos_y), (-220.0, 340.0));
        assert_eq!((d.pos_x, d.pos_y, d.heading), (1.0, 2.0, 0.5));
    }

    #[test]
    fn test_drone_save_entry_idle_drone_unchanged_shape() {
        let d = drone_save_entry(Vec2::ZERO, 0.0, Some(Vec2::new(5.0, 6.0)), None);
        assert_eq!(d.assignment_sector, "Unknown");
        assert_eq!(d.assignment_ore, None);
        assert_eq!((d.assignment_pos_x, d.assignment_pos_y), (5.0, 6.0));
    }

    #[test]
    fn test_legacy_drone_save_without_ore_still_loads() {
        let json = r#"{"assignment_sector":"Unknown","assignment_pos_x":1.0,"assignment_pos_y":2.0,
            "hull_forge":null,"core_fabricator":null,"drone_bay":null,"pos_x":0.0,"pos_y":0.0,"heading":0.0}"#;
        let d: DroneSaveData = serde_json::from_str(json).expect("legacy entry parses");
        assert_eq!(d.assignment_ore, None);
    }
}
