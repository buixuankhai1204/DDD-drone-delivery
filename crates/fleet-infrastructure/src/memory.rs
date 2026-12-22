use std::{collections::HashMap, sync::RwLock};

use async_trait::async_trait;
use fleet_domain::{Drone, DroneId, DroneRepository, RepositoryError};

/// Thread-safe in-memory store with the same optimistic-locking behaviour a
/// database adapter must have.
#[derive(Default)]
pub struct InMemoryDroneRepository {
    drones: RwLock<HashMap<DroneId, Drone>>,
}

impl InMemoryDroneRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

fn poisoned<T>(_: T) -> RepositoryError {
    RepositoryError::Storage("repository lock poisoned".to_owned())
}

#[async_trait]
impl DroneRepository for InMemoryDroneRepository {
    async fn find(&self, id: DroneId) -> Result<Option<Drone>, RepositoryError> {
        Ok(self.drones.read().map_err(poisoned)?.get(&id).cloned())
    }

    async fn list(&self) -> Result<Vec<Drone>, RepositoryError> {
        Ok(self
            .drones
            .read()
            .map_err(poisoned)?
            .values()
            .cloned()
            .collect())
    }

    async fn save(&self, drone: &Drone) -> Result<(), RepositoryError> {
        let mut drones = self.drones.write().map_err(poisoned)?;
        let stored_version = drones.get(&drone.id()).map_or(0, Drone::version);
        if stored_version != drone.version() {
            return Err(RepositoryError::Conflict);
        }

        let mut stored = drone.clone();
        stored.mark_persisted();
        drones.insert(stored.id(), stored);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use fleet_domain::{GeoPoint, ShipmentId};

    use super::*;

    fn drone() -> Drone {
        Drone::register("a", 1_000, 5_000, GeoPoint::new(0.0, 0.0).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn stores_and_reloads_drones() {
        let repo = InMemoryDroneRepository::new();
        let drone = drone();
        repo.save(&drone).await.unwrap();

        let loaded = repo.find(drone.id()).await.unwrap().unwrap();
        assert_eq!(loaded.version(), 1);
        assert_eq!(repo.list().await.unwrap().len(), 1);
        assert!(repo.find(DroneId::new()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_duplicates_and_stale_writes() {
        let repo = InMemoryDroneRepository::new();
        let drone = drone();
        repo.save(&drone).await.unwrap();

        // Same id again, as a "new" drone.
        assert!(matches!(
            repo.save(&drone).await,
            Err(RepositoryError::Conflict)
        ));

        let mut first = repo.find(drone.id()).await.unwrap().unwrap();
        let mut second = first.clone();
        first.reserve(ShipmentId::new()).unwrap();
        second.reserve(ShipmentId::new()).unwrap();

        repo.save(&first).await.unwrap();
        assert!(matches!(
            repo.save(&second).await,
            Err(RepositoryError::Conflict)
        ));
    }
}
