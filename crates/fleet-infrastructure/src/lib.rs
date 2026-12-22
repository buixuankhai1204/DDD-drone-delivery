//! Infrastructure layer of the **Fleet Management** bounded context.
//!
//! Currently an in-memory [`DroneRepository`](fleet_domain::DroneRepository):
//! state is lost on restart. A PostgreSQL adapter can replace it without
//! touching the other layers.

mod demo;
mod memory;

pub use demo::demo_fleet;
pub use memory::InMemoryDroneRepository;
