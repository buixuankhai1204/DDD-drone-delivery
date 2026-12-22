use crate::ids::DroneId;

/// A business rule of the Fleet context was violated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    #[error("coordinates are out of range")]
    InvalidCoordinates,

    #[error("callsign must be 1-{max} characters")]
    InvalidCallsign { max: usize },

    #[error("max payload must be between 1 and {max} grams")]
    InvalidPayload { max: u32 },

    #[error("max range must be between {min} and {max} metres")]
    InvalidRange { min: u32, max: u32 },

    #[error("drone {0} is reserved for another shipment")]
    AlreadyReserved(DroneId),

    #[error("drone {0} is in maintenance and cannot be reserved")]
    NotInService(DroneId),

    #[error("drone {0} has an active reservation and cannot go into maintenance")]
    HasActiveReservation(DroneId),
}
