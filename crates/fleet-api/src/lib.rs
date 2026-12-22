//! Interface layer of the **Fleet Management** bounded context: the REST API.
//!
//! Its `available` / `reservations` endpoints are the contract the Shipping
//! context's `HttpFleetGateway` calls.

mod error;
mod extract;
mod routes;

pub use routes::router;

use std::sync::Arc;

use fleet_application::FleetService;
use fleet_domain::DroneRepository;

#[derive(Clone)]
pub struct AppState {
    pub fleet: FleetService,
}

impl AppState {
    pub fn new(drones: Arc<dyn DroneRepository>) -> Self {
        Self {
            fleet: FleetService::new(drones),
        }
    }
}
