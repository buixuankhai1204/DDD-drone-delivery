use async_trait::async_trait;

use crate::{drone::Drone, ids::DroneId};

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    /// The stored drone changed since it was loaded (optimistic lock), or a
    /// drone with that id already exists.
    #[error("the drone was modified concurrently")]
    Conflict,

    #[error("storage failure: {0}")]
    Storage(String),
}

#[async_trait]
pub trait DroneRepository: Send + Sync {
    async fn find(&self, id: DroneId) -> Result<Option<Drone>, RepositoryError>;

    async fn list(&self) -> Result<Vec<Drone>, RepositoryError>;

    /// Inserts a new drone (`version() == 0`) or updates an existing one.
    /// Fails with [`RepositoryError::Conflict`] when the stored version differs
    /// from `drone.version()`. The caller's copy is not updated.
    async fn save(&self, drone: &Drone) -> Result<(), RepositoryError>;
}
