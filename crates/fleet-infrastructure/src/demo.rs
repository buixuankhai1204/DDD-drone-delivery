use fleet_domain::{Drone, DroneId, GeoPoint};
use uuid::Uuid;

/// Three drones based in Hanoi, with the same ids and capabilities as the
/// Shipping service's in-process stub fleet (2 / 3 / 5 kg payload).
pub fn demo_fleet() -> Vec<Drone> {
    let base = GeoPoint::new(21.0285, 105.8542).expect("valid coordinates");
    let drone = |n: u128, callsign: &str, payload, range| {
        Drone::register_with_id(
            DroneId::from_uuid(Uuid::from_u128(n)),
            callsign,
            payload,
            range,
            base,
        )
        .expect("valid demo drone")
    };
    vec![
        drone(1, "heavy-1", 5_000, 20_000),
        drone(2, "medium-1", 3_000, 10_000),
        drone(3, "light-1", 2_000, 8_000),
    ]
}
