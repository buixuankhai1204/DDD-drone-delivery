use std::sync::Arc;

use fleet_domain::{
    DomainError, Drone, DroneId, DroneRepository, GeoPoint, RepositoryError, ShipmentId,
};

use crate::{
    dto::{AvailabilityQuery, AvailableDroneView, DroneView, RegisterDrone},
    error::ApplicationError,
};

const DEFAULT_LIMIT: usize = 10;
const MAX_LIMIT: usize = 50;
/// How often a change is retried after losing an optimistic-lock race.
const MAX_ATTEMPTS: usize = 3;

type Result<T> = std::result::Result<T, ApplicationError>;

/// All use cases of the Fleet context.
#[derive(Clone)]
pub struct FleetService {
    drones: Arc<dyn DroneRepository>,
}

impl FleetService {
    pub fn new(drones: Arc<dyn DroneRepository>) -> Self {
        Self { drones }
    }

    pub async fn register_drone(&self, command: RegisterDrone) -> Result<DroneView> {
        let base = GeoPoint::new(command.base_latitude, command.base_longitude)?;
        let drone = Drone::register(
            command.callsign,
            command.max_payload_grams,
            command.max_range_m,
            base,
        )?;
        self.drones.save(&drone).await?;
        Ok(DroneView::from(&drone))
    }

    pub async fn get_drone(&self, id: DroneId) -> Result<DroneView> {
        let drone = self.load(id).await?;
        Ok(DroneView::from(&drone))
    }

    pub async fn list_drones(&self) -> Result<Vec<DroneView>> {
        let mut drones = self.drones.list().await?;
        drones.sort_by_key(|d| d.id());
        Ok(drones.iter().map(DroneView::from).collect())
    }

    /// Free drones that can carry the parcel to and from `pickup`, best fit
    /// first: the weakest sufficient drone, then the closest one, so strong
    /// drones stay available for heavy parcels.
    pub async fn find_available(
        &self,
        query: AvailabilityQuery,
    ) -> Result<Vec<AvailableDroneView>> {
        let pickup = GeoPoint::new(query.latitude, query.longitude)?;
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);

        let mut candidates: Vec<_> = self
            .drones
            .list()
            .await?
            .into_iter()
            .filter(|d| d.can_serve(query.payload_grams, &pickup))
            .collect();
        candidates.sort_by_key(|d| (d.max_payload_grams(), d.base().distance_to(&pickup)));

        Ok(candidates
            .iter()
            .take(limit)
            .map(AvailableDroneView::from)
            .collect())
    }

    /// Idempotent per `(drone, shipment)`.
    pub async fn reserve_drone(&self, id: DroneId, shipment: ShipmentId) -> Result<DroneView> {
        self.update(id, |drone| drone.reserve(shipment)).await
    }

    /// Idempotent: releasing a reservation that does not exist succeeds.
    pub async fn release_drone(&self, id: DroneId, shipment: ShipmentId) -> Result<DroneView> {
        self.update(id, |drone| {
            drone.release(shipment);
            Ok(())
        })
        .await
    }

    pub async fn start_maintenance(&self, id: DroneId) -> Result<DroneView> {
        self.update(id, Drone::start_maintenance).await
    }

    pub async fn return_to_service(&self, id: DroneId) -> Result<DroneView> {
        self.update(id, |drone| {
            drone.return_to_service();
            Ok(())
        })
        .await
    }

    async fn load(&self, id: DroneId) -> Result<Drone> {
        self.drones
            .find(id)
            .await?
            .ok_or(ApplicationError::DroneNotFound(id))
    }

    /// Load → change → save, reloading when another writer got there first.
    async fn update<F>(&self, id: DroneId, mut change: F) -> Result<DroneView>
    where
        F: FnMut(&mut Drone) -> std::result::Result<(), DomainError>,
    {
        for _ in 0..MAX_ATTEMPTS {
            let mut drone = self.load(id).await?;
            change(&mut drone)?;
            match self.drones.save(&drone).await {
                Ok(()) => return Ok(DroneView::from(&drone)),
                Err(RepositoryError::Conflict) => continue,
                Err(other) => return Err(other.into()),
            }
        }
        Err(ApplicationError::ConcurrentModification)
    }
}
