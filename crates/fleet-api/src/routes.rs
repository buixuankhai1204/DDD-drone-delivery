use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::{get, post, put},
};
use fleet_application::{AvailabilityQuery, AvailableDroneView, DroneView, RegisterDrone};
use fleet_domain::{DroneId, ShipmentId};
use serde::Serialize;
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::{
    AppState,
    error::ApiError,
    extract::{ApiJson, ApiPath, ApiQuery},
};

type ApiResult<T> = Result<T, ApiError>;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/drones", post(register_drone).get(list_drones))
        .route("/drones/available", get(available_drones))
        .route("/drones/{id}", get(get_drone))
        .route("/drones/{id}/maintenance", post(start_maintenance))
        .route("/drones/{id}/service", post(return_to_service))
        .route(
            "/drones/{id}/reservations/{shipment_id}",
            put(reserve_drone).delete(release_drone),
        );

    Router::new()
        .nest("/api/v1", api)
        .route("/health/live", get(|| async { StatusCode::OK }))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Serialize)]
struct DronesResponse<T> {
    drones: Vec<T>,
}

async fn register_drone(
    State(state): State<AppState>,
    ApiJson(command): ApiJson<RegisterDrone>,
) -> ApiResult<impl IntoResponse> {
    let drone = state.fleet.register_drone(command).await?;
    let location = HeaderValue::from_str(&format!("/api/v1/drones/{}", drone.id))
        .expect("a UUID path is a valid header value");
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(drone),
    ))
}

async fn list_drones(State(state): State<AppState>) -> ApiResult<Json<DronesResponse<DroneView>>> {
    let drones = state.fleet.list_drones().await?;
    Ok(Json(DronesResponse { drones }))
}

async fn available_drones(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<AvailabilityQuery>,
) -> ApiResult<Json<DronesResponse<AvailableDroneView>>> {
    let drones = state.fleet.find_available(query).await?;
    Ok(Json(DronesResponse { drones }))
}

async fn get_drone(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<Json<DroneView>> {
    Ok(Json(state.fleet.get_drone(DroneId::from_uuid(id)).await?))
}

async fn reserve_drone(
    State(state): State<AppState>,
    ApiPath((id, shipment_id)): ApiPath<(Uuid, Uuid)>,
) -> ApiResult<Json<DroneView>> {
    let drone = state
        .fleet
        .reserve_drone(DroneId::from_uuid(id), ShipmentId::from_uuid(shipment_id))
        .await?;
    Ok(Json(drone))
}

async fn release_drone(
    State(state): State<AppState>,
    ApiPath((id, shipment_id)): ApiPath<(Uuid, Uuid)>,
) -> ApiResult<Json<DroneView>> {
    let drone = state
        .fleet
        .release_drone(DroneId::from_uuid(id), ShipmentId::from_uuid(shipment_id))
        .await?;
    Ok(Json(drone))
}

async fn start_maintenance(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<Json<DroneView>> {
    Ok(Json(
        state
            .fleet
            .start_maintenance(DroneId::from_uuid(id))
            .await?,
    ))
}

async fn return_to_service(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<Json<DroneView>> {
    Ok(Json(
        state
            .fleet
            .return_to_service(DroneId::from_uuid(id))
            .await?,
    ))
}
