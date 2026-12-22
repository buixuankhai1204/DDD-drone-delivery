use std::{env, net::SocketAddr, sync::Arc};

use anyhow::{Context, Result};
use fleet_api::{AppState, router};
use fleet_domain::DroneRepository;
use fleet_infrastructure::{InMemoryDroneRepository, demo_fleet};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// Environment variables:
///
/// | Variable            | Default        | Notes                                    |
/// |---------------------|----------------|------------------------------------------|
/// | `FLEET_BIND_ADDR`   | `0.0.0.0:8081` |                                          |
/// | `SEED_DEMO_DRONES`  | `false`        | `true` registers three demo drones       |
/// | `RUST_LOG`          | `info`         |                                          |
#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")),
        )
        .init();

    let bind_addr: SocketAddr = env::var("FLEET_BIND_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8081".to_owned())
        .parse()
        .context("FLEET_BIND_ADDR must be a socket address like 0.0.0.0:8081")?;

    let repository = Arc::new(InMemoryDroneRepository::new());
    if env::var("SEED_DEMO_DRONES").is_ok_and(|v| v.eq_ignore_ascii_case("true")) {
        for drone in demo_fleet() {
            repository
                .save(&drone)
                .await
                .context("cannot seed demo drones")?;
        }
        tracing::info!("seeded demo drones");
    }

    let app = router(AppState::new(repository));
    let listener = TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("cannot bind {bind_addr}"))?;
    tracing::info!(addr = %bind_addr, "fleet service listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("shutdown signal received");
        })
        .await
        .context("server error")
}
