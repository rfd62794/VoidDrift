use bevy::prelude::*;
use crate::components::*;
use crate::config::VisualConfig;
use crate::economy::cargo::ship_docked_economy_system;
use crate::systems::persistence::save::AutosaveEvent;
use super::test_station;

fn economy_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(VisualConfig::load());
    app.init_resource::<RequestsTabState>();
    app.init_resource::<FleetCount>();
    app.add_event::<ShipDockedWithCargo>();
    app.add_event::<ShipDockedWithBottle>();
    app.add_event::<FulfillRequestEvent>();
    app.add_event::<RepairStationEvent>();
    app.add_event::<AutosaveEvent>();
    app.add_systems(Update, ship_docked_economy_system);
    app
}

#[test]
fn ship_docked_with_cargo_increments_iron_reserves() {
    let mut app = economy_app();
    let station = app.world_mut().spawn((test_station(), Transform::default())).id();
    // Send cargo event before update
    app.world_mut().resource_mut::<Events<ShipDockedWithCargo>>().send(ShipDockedWithCargo {
        ship_entity: station, // entity field — not actually used for cargo path
        ore_type: OreDeposit::Iron,
        amount: 10.0,
        despawn: false,
    });
    app.update();
    let mut q = app.world_mut().query::<&Station>();
    let s = q.single(app.world());
    assert_eq!(s.iron_reserves, 10.0, "iron_reserves should increase by event amount");
}

#[test]
fn ship_docked_with_cargo_does_not_despawn_drone() {
    let mut app = economy_app();
    app.world_mut().spawn((test_station(), Transform::default()));
    let drone = app.world_mut().spawn((
        AutonomousShip { state: AutonomousShipState::Holding, cargo: 0.0, cargo_type: OreDeposit::Iron },
        Drone { class: DroneClass::Mining, tier: 1 },
        Transform::default(),
    )).id();
    app.world_mut().resource_mut::<Events<ShipDockedWithCargo>>().send(ShipDockedWithCargo {
        ship_entity: drone,
        ore_type: OreDeposit::Iron,
        amount: 50.0,
        despawn: false,
    });
    app.update();
    assert!(
        app.world().get_entity(drone).is_ok(),
        "Drone must not be despawned when despawn: false"
    );
}

#[test]
fn ship_docked_with_cargo_despawn_false_does_not_touch_fleet_count() {
    let mut app = economy_app();
    app.world_mut().spawn((test_station(), Transform::default()));
    let dummy = app.world_mut().spawn(Transform::default()).id();
    app.world_mut().resource_mut::<Events<ShipDockedWithCargo>>().send(ShipDockedWithCargo {
        ship_entity: dummy,
        ore_type: OreDeposit::Iron,
        amount: 10.0,
        despawn: false,
    });
    app.update();
    let fleet = app.world().resource::<FleetCount>();
    assert_eq!(fleet.total, 0, "ship_docked_economy_system must not modify FleetCount");
    assert_eq!(fleet.available, 0);
    assert_eq!(fleet.deployed, 0);
}

// Regression for #61: drones built by the factory must spawn with visual
// geometry (rocket parts as Mesh2d children), not as a bare entity.
#[test]
fn auto_build_drones_spawns_drone_with_visual_children() {
    use crate::config::BalanceConfig;
    use crate::economy::process::auto_build_drones_system;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let bcfg = BalanceConfig::load();
    app.insert_resource(VisualConfig::load());
    app.init_resource::<FleetCount>();
    app.init_resource::<ProductionToggles>();
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<ColorMaterial>>();
    app.add_systems(Update, auto_build_drones_system);

    let mut station = test_station();
    station.hull_plate_reserves = bcfg.drone.cost_hulls;
    station.thruster_reserves = bcfg.drone.cost_thrusters;
    station.ai_cores = bcfg.drone.cost_cores;
    station.drone_build_progress = 1.0;
    app.insert_resource(bcfg);
    app.world_mut().spawn((station, Transform::default()));

    app.update();

    let mut drones = app
        .world_mut()
        .query_filtered::<(Entity, Option<&Children>), (With<AutonomousShip>, With<Drone>)>();
    let built: Vec<_> = drones.iter(app.world()).map(|(e, c)| (e, c.map(|c| c.len()).unwrap_or(0))).collect();
    assert_eq!(built.len(), 1, "exactly one drone should be built");
    let (drone, child_count) = built[0];
    assert!(child_count > 0, "factory-built drone must have visual children (#61)");
    let children: Vec<Entity> = app.world().get::<Children>(drone).unwrap().iter().copied().collect();
    assert!(
        children.iter().any(|c| app.world().get::<Mesh2d>(*c).is_some()),
        "factory-built drone must have at least one Mesh2d child (#61)"
    );
}
