//! Application layer of the **Fleet Management** bounded context: the use
//! cases, plus the command/view types they exchange with the interface layer.

mod dto;
mod error;
mod service;

pub use dto::{AvailabilityQuery, AvailableDroneView, DroneView, GeoPointView, RegisterDrone};
pub use error::ApplicationError;
pub use service::FleetService;
