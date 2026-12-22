//! Domain layer of the **Fleet Management** bounded context.
//!
//! Owns the drones: what they can carry, where they are based, whether they
//! are in service and which shipment (if any) they are reserved for. Depends
//! on nothing but the standard library and a few small utility crates.

mod drone;
mod error;
mod geo;
mod ids;
mod repository;

pub use drone::{Drone, DroneStatus};
pub use error::DomainError;
pub use geo::GeoPoint;
pub use ids::{DroneId, ShipmentId};
pub use repository::{DroneRepository, RepositoryError};
