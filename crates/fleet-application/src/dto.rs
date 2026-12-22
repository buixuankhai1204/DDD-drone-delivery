use fleet_domain::{Drone, GeoPoint};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Command: put a new drone into the fleet.
#[derive(Debug, Clone, Deserialize)]
pub struct RegisterDrone {
    pub callsign: String,
    pub max_payload_grams: u32,
    pub max_range_m: u32,
    pub base_latitude: f64,
    pub base_longitude: f64,
}

/// Query: which free drones can take this parcel from this pickup point?
#[derive(Debug, Clone, Deserialize)]
pub struct AvailabilityQuery {
    pub payload_grams: u32,
    pub latitude: f64,
    pub longitude: f64,
    /// Defaults to 10, capped at 50.
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GeoPointView {
    pub latitude: f64,
    pub longitude: f64,
}

impl From<&GeoPoint> for GeoPointView {
    fn from(point: &GeoPoint) -> Self {
        Self {
            latitude: point.latitude(),
            longitude: point.longitude(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DroneView {
    pub id: Uuid,
    pub callsign: String,
    pub max_payload_grams: u32,
    pub max_range_m: u32,
    pub base: GeoPointView,
    pub status: &'static str,
    pub reserved_for: Option<Uuid>,
}

impl From<&Drone> for DroneView {
    fn from(drone: &Drone) -> Self {
        Self {
            id: drone.id().as_uuid(),
            callsign: drone.callsign().to_owned(),
            max_payload_grams: drone.max_payload_grams(),
            max_range_m: drone.max_range_m(),
            base: drone.base().into(),
            status: drone.status().as_str(),
            reserved_for: drone.reserved_for().map(|s| s.as_uuid()),
        }
    }
}

/// What the Shipping context needs to know about a candidate drone.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AvailableDroneView {
    pub id: Uuid,
    pub max_payload_grams: u32,
    pub max_range_m: u32,
}

impl From<&Drone> for AvailableDroneView {
    fn from(drone: &Drone) -> Self {
        Self {
            id: drone.id().as_uuid(),
            max_payload_grams: drone.max_payload_grams(),
            max_range_m: drone.max_range_m(),
        }
    }
}
