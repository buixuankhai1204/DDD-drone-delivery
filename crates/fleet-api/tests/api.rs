//! End-to-end tests of the Fleet REST API: real router and use cases on the
//! in-memory repository, so they need no database.

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use fleet_api::{AppState, router};
use fleet_domain::DroneRepository;
use fleet_infrastructure::{InMemoryDroneRepository, demo_fleet};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

const HEAVY: &str = "00000000-0000-0000-0000-000000000001"; // 5 kg
const MEDIUM: &str = "00000000-0000-0000-0000-000000000002"; // 3 kg
const LIGHT: &str = "00000000-0000-0000-0000-000000000003"; // 2 kg

struct Api(Router);

impl Api {
    async fn seeded() -> Self {
        let repository = Arc::new(InMemoryDroneRepository::new());
        for drone in demo_fleet() {
            repository.save(&drone).await.unwrap();
        }
        Self(router(AppState::new(repository)))
    }

    async fn send(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(uri);
        let body = match body {
            Some(json) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .0
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, json)
    }

    async fn available(&self, payload: u32) -> Vec<String> {
        let uri = format!(
            "/api/v1/drones/available?payload_grams={payload}&latitude=21.03&longitude=105.85"
        );
        let (status, body) = self.send(Method::GET, &uri, None).await;
        assert_eq!(status, StatusCode::OK);
        body["drones"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["id"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn reserve(&self, drone: &str, shipment: Uuid) -> (StatusCode, Value) {
        let uri = format!("/api/v1/drones/{drone}/reservations/{shipment}");
        self.send(Method::PUT, &uri, None).await
    }

    async fn release(&self, drone: &str, shipment: Uuid) -> (StatusCode, Value) {
        let uri = format!("/api/v1/drones/{drone}/reservations/{shipment}");
        self.send(Method::DELETE, &uri, None).await
    }
}

fn error_code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap()
}

#[tokio::test]
async fn registers_and_reads_back_a_drone() {
    let api = Api(router(AppState::new(Arc::new(
        InMemoryDroneRepository::new(),
    ))));

    let (status, created) = api
        .send(
            Method::POST,
            "/api/v1/drones",
            Some(json!({
                "callsign": " scout-7 ", "max_payload_grams": 1500, "max_range_m": 6000,
                "base_latitude": 21.03, "base_longitude": 105.85
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["callsign"], "scout-7");
    assert_eq!(created["status"], "active");
    assert_eq!(created["reserved_for"], Value::Null);

    let uri = format!("/api/v1/drones/{}", created["id"].as_str().unwrap());
    let (status, fetched) = api.send(Method::GET, &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);

    let (_, list) = api.send(Method::GET, "/api/v1/drones", None).await;
    assert_eq!(list["drones"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn rejects_invalid_input() {
    let api = Api::seeded().await;

    let (status, body) = api
        .send(
            Method::POST,
            "/api/v1/drones",
            Some(json!({
                "callsign": "x", "max_payload_grams": 0, "max_range_m": 6000,
                "base_latitude": 21.0, "base_longitude": 105.0
            })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&body), "invalid_drone");

    let (status, body) = api
        .send(
            Method::GET,
            "/api/v1/drones/available?payload_grams=100&latitude=95&longitude=0",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&body), "invalid_coordinates");

    let (status, body) = api
        .send(
            Method::GET,
            "/api/v1/drones/available?payload_grams=abc",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_code(&body), "invalid_request");

    let (status, body) = api
        .send(
            Method::POST,
            "/api/v1/drones",
            Some(json!({"callsign": "x"})),
        )
        .await;
    assert!(status.is_client_error());
    assert_eq!(error_code(&body), "invalid_request");
}

#[tokio::test]
async fn availability_filters_by_payload_and_ranks_best_fit_first() {
    let api = Api::seeded().await;

    assert_eq!(api.available(1_000).await, [LIGHT, MEDIUM, HEAVY]);
    assert_eq!(api.available(2_500).await, [MEDIUM, HEAVY]);
    assert_eq!(api.available(4_000).await, [HEAVY]);
    assert!(api.available(6_000).await.is_empty());

    let (_, body) = api
        .send(
            Method::GET,
            "/api/v1/drones/available?payload_grams=1000&latitude=21.03&longitude=105.85&limit=2",
            None,
        )
        .await;
    assert_eq!(body["drones"].as_array().unwrap().len(), 2);
    // Exactly the fields Shipping's gateway reads.
    assert_eq!(
        body["drones"][0],
        json!({"id": LIGHT, "max_payload_grams": 2000, "max_range_m": 8000})
    );
}

#[tokio::test]
async fn pickup_beyond_range_is_not_served() {
    let api = Api::seeded().await;
    let (_, body) = api
        .send(
            Method::GET,
            // ~ 150 km away from the Hanoi base: beyond every demo drone.
            "/api/v1/drones/available?payload_grams=1000&latitude=22.4&longitude=105.85",
            None,
        )
        .await;
    assert!(body["drones"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn reservation_lifecycle() {
    let api = Api::seeded().await;
    let (shipment, other) = (Uuid::now_v7(), Uuid::now_v7());

    let (status, drone) = api.reserve(LIGHT, shipment).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(drone["reserved_for"], shipment.to_string());
    assert_eq!(api.available(1_000).await, [MEDIUM, HEAVY]);

    // Same shipment again: idempotent. Another shipment: conflict.
    assert_eq!(api.reserve(LIGHT, shipment).await.0, StatusCode::OK);
    let (status, body) = api.reserve(LIGHT, other).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_code(&body), "drone_already_reserved");

    // A stranger cannot release it; the owner can, repeatedly.
    let (status, drone) = api.release(LIGHT, other).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(drone["reserved_for"], shipment.to_string());
    assert_eq!(api.release(LIGHT, shipment).await.0, StatusCode::OK);
    assert_eq!(api.release(LIGHT, shipment).await.0, StatusCode::OK);
    assert_eq!(api.available(1_000).await, [LIGHT, MEDIUM, HEAVY]);
}

#[tokio::test]
async fn unknown_drone_is_404() {
    let api = Api::seeded().await;
    let missing = Uuid::now_v7().to_string();

    let (status, body) = api.reserve(&missing, Uuid::now_v7()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error_code(&body), "drone_not_found");
    assert_eq!(
        api.release(&missing, Uuid::now_v7()).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api.send(Method::GET, &format!("/api/v1/drones/{missing}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn maintenance_takes_a_drone_out_of_rotation() {
    let api = Api::seeded().await;
    let shipment = Uuid::now_v7();

    // Not while reserved.
    api.reserve(LIGHT, shipment).await;
    let (status, body) = api
        .send(
            Method::POST,
            &format!("/api/v1/drones/{LIGHT}/maintenance"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_code(&body), "drone_has_reservation");
    api.release(LIGHT, shipment).await;

    let (status, drone) = api
        .send(
            Method::POST,
            &format!("/api/v1/drones/{LIGHT}/maintenance"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(drone["status"], "maintenance");
    assert_eq!(api.available(1_000).await, [MEDIUM, HEAVY]);

    let (status, body) = api.reserve(LIGHT, shipment).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_code(&body), "drone_not_in_service");

    let (status, drone) = api
        .send(
            Method::POST,
            &format!("/api/v1/drones/{LIGHT}/service"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(drone["status"], "active");
    assert_eq!(api.available(1_000).await, [LIGHT, MEDIUM, HEAVY]);
}

#[tokio::test]
async fn concurrent_reservations_have_exactly_one_winner() {
    let api = Arc::new(Api::seeded().await);

    let tasks: Vec<_> = (0..16)
        .map(|_| {
            let api = Arc::clone(&api);
            tokio::spawn(async move { api.reserve(HEAVY, Uuid::now_v7()).await.0 })
        })
        .collect();

    let mut winners = 0;
    for task in tasks {
        if task.await.unwrap() == StatusCode::OK {
            winners += 1;
        }
    }
    assert_eq!(winners, 1);
}

#[tokio::test]
async fn health_probe_answers() {
    let api = Api::seeded().await;
    assert_eq!(
        api.send(Method::GET, "/health/live", None).await.0,
        StatusCode::OK
    );
}
