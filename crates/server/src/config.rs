//! Server configuration, from the environment (see the crate README for the variables).

use std::{net::SocketAddr, time::Duration};

/// Origins allowed by default: the public site and any local dev server (any port).
pub const DEFAULT_ORIGINS: &str = "https://jonathanperis.dev,http://localhost,http://127.0.0.1";

#[derive(Clone, Debug)]
pub struct Config {
    /// Listen address (`ITAVERSO_ADDR`).
    pub addr: SocketAddr,
    /// Browser origins allowed on `/ws` and by CORS (`ITAVERSO_ALLOWED_ORIGINS`, comma separated).
    /// An entry without a port also allows that origin on any port (`http://localhost` allows
    /// `http://localhost:5173`).
    pub allowed_origins: Vec<String>,
    /// How often pending changes are flushed to each client as one Delta (5 Hz).
    pub tick: Duration,
    /// A Heartbeat is sent when a connection has been quiet this long.
    pub heartbeat: Duration,
    /// A send that takes longer than this closes the connection (the client is stuck).
    pub send_timeout: Duration,
    /// How long shutdown waits for WebSocket sessions to close.
    pub shutdown_grace: Duration,
    /// Largest accepted viewport side in canvas px. The whole map is about 95,000 × 20,000 px.
    pub max_viewport_px: f32,
    /// Largest accepted client frame in bytes.
    pub max_client_frame: usize,
    /// Run the Open-Meteo weather feed (#53) when not in `--demo` (`ITAVERSO_WEATHER`, default on).
    pub weather: bool,
    /// Run the deterministic car traffic simulation (#64) (`ITAVERSO_CARS`, default on).
    pub cars: bool,
    /// Maximum number of active simulated cars (`ITAVERSO_CAR_CAP`, default 500).
    pub car_cap: usize,
    /// Deterministic PRNG seed for the car simulation (`ITAVERSO_CAR_SEED`).
    pub car_seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], 8080)),
            allowed_origins: parse_origins(DEFAULT_ORIGINS),
            tick: Duration::from_millis(200),
            heartbeat: Duration::from_secs(15),
            send_timeout: Duration::from_secs(10),
            shutdown_grace: Duration::from_secs(5),
            max_viewport_px: 200_000.0,
            max_client_frame: 16 * 1024,
            weather: true,
            cars: true,
            car_cap: crate::cars::DEFAULT_CAR_CAP,
            car_seed: crate::cars::DEFAULT_CAR_SEED,
        }
    }
}

impl Config {
    /// Defaults overridden by `ITAVERSO_ADDR` and `ITAVERSO_ALLOWED_ORIGINS`.
    pub fn from_env() -> Result<Self, String> {
        let mut cfg = Self::default();
        if let Ok(addr) = std::env::var("ITAVERSO_ADDR") {
            cfg.addr = addr
                .parse()
                .map_err(|e| format!("ITAVERSO_ADDR={addr:?}: {e}"))?;
        }
        if let Ok(origins) = std::env::var("ITAVERSO_ALLOWED_ORIGINS") {
            cfg.allowed_origins = parse_origins(&origins);
        }
        if let Ok(v) = std::env::var("ITAVERSO_WEATHER") {
            cfg.weather =
                parse_switch(&v).ok_or(format!("ITAVERSO_WEATHER={v:?}: use on or off"))?;
        }
        if let Ok(v) = std::env::var("ITAVERSO_CARS") {
            cfg.cars = parse_switch(&v).ok_or(format!("ITAVERSO_CARS={v:?}: use on or off"))?;
        }
        if let Ok(v) = std::env::var("ITAVERSO_CAR_CAP") {
            cfg.car_cap = v
                .trim()
                .parse()
                .map_err(|e| format!("ITAVERSO_CAR_CAP={v:?}: {e}"))?;
        }
        if let Ok(v) = std::env::var("ITAVERSO_CAR_SEED") {
            cfg.car_seed = v
                .trim()
                .parse()
                .map_err(|e| format!("ITAVERSO_CAR_SEED={v:?}: {e}"))?;
        }
        Ok(cfg)
    }

    /// Whether a browser `Origin` header value may use the server.
    pub fn origin_allowed(&self, origin: &str) -> bool {
        self.allowed_origins.iter().any(|allowed| {
            origin == allowed
                || origin
                    .strip_prefix(allowed.as_str())
                    .and_then(|rest| rest.strip_prefix(':'))
                    .is_some_and(|port| {
                        !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
                    })
        })
    }
}

fn parse_switch(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_origins(s: &str) -> Vec<String> {
    s.split(',')
        .map(|o| o.trim().trim_end_matches('/').to_owned())
        .filter(|o| !o.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        let cfg = Config::default();
        assert!(cfg.origin_allowed("https://jonathanperis.dev"));
        assert!(cfg.origin_allowed("http://localhost:8080"));
        assert!(cfg.origin_allowed("http://127.0.0.1:5173"));
        assert!(!cfg.origin_allowed("https://jonathanperis.dev.evil.example"));
        assert!(!cfg.origin_allowed("http://localhost.evil.example"));
        assert!(!cfg.origin_allowed("http://localhost:"));
        assert!(!cfg.origin_allowed("http://jonathanperis.dev"));
        assert!(!cfg.origin_allowed("null"));
    }

    #[test]
    fn switches() {
        assert_eq!(parse_switch(" Off "), Some(false));
        assert_eq!(parse_switch("1"), Some(true));
        assert_eq!(parse_switch("maybe"), None);
    }

    #[test]
    fn origin_list_is_trimmed() {
        assert_eq!(
            parse_origins(" https://a.example/ , ,http://localhost"),
            ["https://a.example", "http://localhost"]
        );
    }
}
