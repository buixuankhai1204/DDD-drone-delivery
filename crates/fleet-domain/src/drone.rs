use crate::{
    error::DomainError,
    geo::GeoPoint,
    ids::{DroneId, ShipmentId},
};

const MAX_CALLSIGN_LEN: usize = 40;
const MAX_PAYLOAD_GRAMS: u32 = 20_000;
const MIN_RANGE_M: u32 = 500;
const MAX_RANGE_M: u32 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroneStatus {
    /// Flying or ready to fly; can be reserved when free.
    Active,
    /// Grounded; cannot be reserved.
    Maintenance,
}

impl DroneStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Maintenance => "maintenance",
        }
    }
}

/// The aggregate root of the Fleet context.
///
/// A drone is reserved for at most one shipment at a time. All changes go
/// through its methods so the invariants hold; `version` supports optimistic
/// locking in the repository.
#[derive(Debug, Clone, PartialEq)]
pub struct Drone {
    id: DroneId,
    callsign: String,
    max_payload_grams: u32,
    max_range_m: u32,
    base: GeoPoint,
    status: DroneStatus,
    reserved_for: Option<ShipmentId>,
    version: u64,
}

impl Drone {
    /// Registers a new drone with a generated id.
    pub fn register(
        callsign: impl AsRef<str>,
        max_payload_grams: u32,
        max_range_m: u32,
        base: GeoPoint,
    ) -> Result<Self, DomainError> {
        Self::register_with_id(
            DroneId::new(),
            callsign,
            max_payload_grams,
            max_range_m,
            base,
        )
    }

    /// Like [`register`](Self::register) with a caller-chosen id (fixtures,
    /// imports).
    pub fn register_with_id(
        id: DroneId,
        callsign: impl AsRef<str>,
        max_payload_grams: u32,
        max_range_m: u32,
        base: GeoPoint,
    ) -> Result<Self, DomainError> {
        let callsign = callsign.as_ref().trim();
        if callsign.is_empty() || callsign.chars().count() > MAX_CALLSIGN_LEN {
            return Err(DomainError::InvalidCallsign {
                max: MAX_CALLSIGN_LEN,
            });
        }
        if !(1..=MAX_PAYLOAD_GRAMS).contains(&max_payload_grams) {
            return Err(DomainError::InvalidPayload {
                max: MAX_PAYLOAD_GRAMS,
            });
        }
        if !(MIN_RANGE_M..=MAX_RANGE_M).contains(&max_range_m) {
            return Err(DomainError::InvalidRange {
                min: MIN_RANGE_M,
                max: MAX_RANGE_M,
            });
        }

        Ok(Self {
            id,
            callsign: callsign.to_owned(),
            max_payload_grams,
            max_range_m,
            base,
            status: DroneStatus::Active,
            reserved_for: None,
            version: 0,
        })
    }

    pub const fn id(&self) -> DroneId {
        self.id
    }

    pub fn callsign(&self) -> &str {
        &self.callsign
    }

    pub const fn max_payload_grams(&self) -> u32 {
        self.max_payload_grams
    }

    pub const fn max_range_m(&self) -> u32 {
        self.max_range_m
    }

    pub const fn base(&self) -> &GeoPoint {
        &self.base
    }

    pub const fn status(&self) -> DroneStatus {
        self.status
    }

    pub const fn reserved_for(&self) -> Option<ShipmentId> {
        self.reserved_for
    }

    /// Version of the stored state this copy was loaded from (0 = never saved).
    pub const fn version(&self) -> u64 {
        self.version
    }

    /// Called by repositories after they stored this state.
    pub fn mark_persisted(&mut self) {
        self.version += 1;
    }

    /// In service, not reserved, strong enough and close enough to `pickup`.
    pub fn can_serve(&self, payload_grams: u32, pickup: &GeoPoint) -> bool {
        self.status == DroneStatus::Active
            && self.reserved_for.is_none()
            && self.max_payload_grams >= payload_grams
            && self.base.distance_to(pickup) <= self.max_range_m
    }

    /// Reserves the drone for `shipment`. Idempotent for the same shipment.
    pub fn reserve(&mut self, shipment: ShipmentId) -> Result<(), DomainError> {
        match self.reserved_for {
            Some(owner) if owner == shipment => Ok(()),
            Some(_) => Err(DomainError::AlreadyReserved(self.id)),
            None if self.status != DroneStatus::Active => Err(DomainError::NotInService(self.id)),
            None => {
                self.reserved_for = Some(shipment);
                Ok(())
            }
        }
    }

    /// Drops the reservation if it belongs to `shipment`; anything else is a
    /// no-op so callers can retry safely.
    pub fn release(&mut self, shipment: ShipmentId) {
        if self.reserved_for == Some(shipment) {
            self.reserved_for = None;
        }
    }

    pub fn start_maintenance(&mut self) -> Result<(), DomainError> {
        if self.reserved_for.is_some() {
            return Err(DomainError::HasActiveReservation(self.id));
        }
        self.status = DroneStatus::Maintenance;
        Ok(())
    }

    pub fn return_to_service(&mut self) {
        self.status = DroneStatus::Active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(lat: f64, lon: f64) -> GeoPoint {
        GeoPoint::new(lat, lon).unwrap()
    }

    fn drone() -> Drone {
        Drone::register("alpha-1", 3_000, 10_000, point(21.03, 105.85)).unwrap()
    }

    #[test]
    fn registration_validates_its_input() {
        let base = point(0.0, 0.0);
        assert!(matches!(
            Drone::register("  ", 1_000, 5_000, base),
            Err(DomainError::InvalidCallsign { .. })
        ));
        assert!(matches!(
            Drone::register("a", 0, 5_000, base),
            Err(DomainError::InvalidPayload { .. })
        ));
        assert!(matches!(
            Drone::register("a", 1_000, 100, base),
            Err(DomainError::InvalidRange { .. })
        ));
        assert_eq!(
            Drone::register("  a ", 1_000, 5_000, base)
                .unwrap()
                .callsign(),
            "a"
        );
    }

    #[test]
    fn reserving_is_idempotent_per_shipment_and_exclusive() {
        let (first, second) = (ShipmentId::new(), ShipmentId::new());
        let mut drone = drone();

        drone.reserve(first).unwrap();
        drone.reserve(first).unwrap();
        assert_eq!(drone.reserved_for(), Some(first));
        assert!(matches!(
            drone.reserve(second),
            Err(DomainError::AlreadyReserved(_))
        ));
    }

    #[test]
    fn only_the_owner_can_release() {
        let (owner, other) = (ShipmentId::new(), ShipmentId::new());
        let mut drone = drone();
        drone.reserve(owner).unwrap();

        drone.release(other);
        assert_eq!(drone.reserved_for(), Some(owner));
        drone.release(owner);
        assert_eq!(drone.reserved_for(), None);
        drone.release(owner); // already free: still fine
    }

    #[test]
    fn maintenance_blocks_reservations_and_needs_a_free_drone() {
        let shipment = ShipmentId::new();
        let mut drone = drone();

        drone.reserve(shipment).unwrap();
        assert!(matches!(
            drone.start_maintenance(),
            Err(DomainError::HasActiveReservation(_))
        ));

        drone.release(shipment);
        drone.start_maintenance().unwrap();
        assert!(matches!(
            drone.reserve(shipment),
            Err(DomainError::NotInService(_))
        ));

        drone.return_to_service();
        drone.reserve(shipment).unwrap();
    }

    #[test]
    fn can_serve_checks_status_reservation_payload_and_distance() {
        let near = point(21.04, 105.85);
        let far = point(22.5, 105.85);
        let mut drone = drone();

        assert!(drone.can_serve(3_000, &near));
        assert!(!drone.can_serve(3_001, &near));
        assert!(!drone.can_serve(1_000, &far));

        drone.reserve(ShipmentId::new()).unwrap();
        assert!(!drone.can_serve(1_000, &near));
    }
}
