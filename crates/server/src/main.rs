//! `itaverso-server [--demo]`: see the crate README for the protocol and the environment.

use std::sync::Arc;

use itaverso_server::{
    AppState, Config, DEFAULT_CHANGE_CAPACITY, adsb, ais, buses, cars, clouds, demo, serve,
    weather, world::World,
};
use tracing::info;
use tracing_subscriber::EnvFilter;

const USAGE: &str = "usage: itaverso-server [--demo]

  --demo   run a deterministic fake feed (ships, aircraft, weather around Itanhaém)
           instead of the live feeds

environment:
  ITAVERSO_ADDR             listen address (default 127.0.0.1:8080)
  ITAVERSO_ALLOWED_ORIGINS  comma-separated browser origins (default https://jonathanperis.dev,http://localhost,http://127.0.0.1)
  ITAVERSO_ADSB             off = no ADS-B feed (default on: adsb.fi, polled only while a viewer is connected)
  ITAVERSO_AIS              off = no AIS feed (default on when AISSTREAM_API_KEY is set)
  AISSTREAM_API_KEY         aisstream.io key; without it the AIS feed stays off
  ITAVERSO_WEATHER          on|off: the Open-Meteo weather feed (default on, ignored with --demo)
  ITAVERSO_CLOUDS           off = no cloud mask feed (default on: NASA GIBS GOES-East, every 10 min)
  ITAVERSO_BUSES            off = no scheduled bus feed (default on: ARTESP + municipal schedules)
  ITAVERSO_BUSES_TIME       fixed timestamp (ISO-8601 or Unix s) for scheduled buses (testing)
  ITAVERSO_CARS             on|off: deterministic car simulation (#64, default on)
  ITAVERSO_CAR_CAP          max simulated cars (default 500)
  ITAVERSO_CAR_SEED         64-bit decimal RNG seed for simulated cars
  ITAVERSO_LOG_FORMAT       text|json: log lines for a terminal or one JSON object per line (default text)
  RUST_LOG                  log filter (default info)";

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let json_logs = match std::env::var("ITAVERSO_LOG_FORMAT")
        .as_deref()
        .map(str::trim)
    {
        Err(std::env::VarError::NotPresent) | Ok("" | "text") => false,
        Ok("json") => true,
        Err(std::env::VarError::NotUnicode(_)) => {
            eprintln!("ITAVERSO_LOG_FORMAT is not valid UTF-8: use text or json");
            return std::process::ExitCode::from(2);
        }
        Ok(other) => {
            eprintln!("ITAVERSO_LOG_FORMAT={other:?}: use text or json");
            return std::process::ExitCode::from(2);
        }
    };
    let logs = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()));
    if json_logs {
        // One JSON object per line, fields flattened, for log shippers (#55).
        logs.json()
            .flatten_event(true)
            .with_current_span(false)
            .init();
    } else {
        logs.init();
    }

    let mut demo_feed = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--demo" => demo_feed = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return std::process::ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument {other:?}\n\n{USAGE}");
                return std::process::ExitCode::from(2);
            }
        }
    }
    let cfg = match Config::from_env() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{e}");
            return std::process::ExitCode::from(2);
        }
    };
    match run(cfg, demo_feed).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("itaverso-server: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run(cfg: Config, demo_feed: bool) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(cfg.addr).await?;
    let world = Arc::new(World::new(DEFAULT_CHANGE_CAPACITY));
    let weather_feed = cfg.weather && !demo_feed;
    let state = AppState::new(world.clone(), cfg);
    info!(
        addr = %listener.local_addr()?,
        origins = ?state.cfg.allowed_origins,
        demo = demo_feed,
        weather = weather_feed,
        "itaverso-server listening (GET /healthz, /metrics, /ws; POST /report)"
    );
    if switch_on("ITAVERSO_BUSES") {
        tokio::spawn(buses::run(
            world.clone(),
            state.buses.clone(),
            state.shutdown_rx(),
        ));
    }
    if state.cfg.cars {
        tokio::spawn(cars::run(
            world.clone(),
            state.cars.clone(),
            state.cfg.car_seed,
            state.cfg.car_cap,
            state.shutdown_rx(),
        ));
    }
    if demo_feed {
        tokio::spawn(demo::run(world, state.shutdown_rx()));
    } else {
        if switch_on("ITAVERSO_ADSB") {
            let metrics = state.metrics.clone();
            tokio::spawn(adsb::run(
                world.clone(),
                state.adsb.clone(),
                state.metrics.feeds.register(adsb::FEED_NAME),
                move || {
                    metrics
                        .connections_open
                        .load(std::sync::atomic::Ordering::Relaxed)
                        .max(0) as usize
                },
                state.shutdown_rx(),
            ));
        }
        if switch_on("ITAVERSO_AIS") {
            match ais::ApiKey::from_env() {
                Some(key) => {
                    let feed = state.metrics.feeds.register(ais::FEED_NAME);
                    tokio::spawn(ais::run(
                        world.clone(),
                        state.ais.clone(),
                        feed,
                        key,
                        state.shutdown_rx(),
                    ));
                }
                None => info!("ais: {} is not set, AIS feed off", ais::KEY_VAR),
            }
        }
        // Both feeds write the one Weather entity.
        let sky = Arc::new(weather::Sky::new(world.clone()));
        if weather_feed {
            let (metrics, shutdown, sky) =
                (state.metrics.clone(), state.shutdown_rx(), sky.clone());
            tokio::spawn(async move { weather::run(sky, &metrics.feeds, shutdown).await });
        }
        if switch_on("ITAVERSO_CLOUDS") {
            let (metrics, shutdown, st) = (
                state.metrics.clone(),
                state.shutdown_rx(),
                state.clouds.clone(),
            );
            tokio::spawn(async move { clouds::run(sky, &metrics.feeds, st, shutdown).await });
        }
    }
    serve(listener, state, shutdown_signal()).await
}

/// A default-on switch: `ITAVERSO_ADSB=off` (or `0`, `false`, `no`) turns the ADS-B feed off,
/// `ITAVERSO_AIS=off` the AIS feed, `ITAVERSO_CLOUDS=off` the clouds feed.
fn switch_on(var: &str) -> bool {
    std::env::var(var).map_or(true, |v| {
        !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        )
    })
}

/// Ctrl-C, or SIGTERM on Unix (what container runtimes send).
async fn shutdown_signal() {
    // A handler that fails to install must not count as a signal: log it and wait on the other.
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::warn!("cannot listen for Ctrl-C: {e}");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => {
                tracing::warn!("cannot listen for SIGTERM: {e}");
                std::future::pending().await
            }
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = term => {}
    }
}
