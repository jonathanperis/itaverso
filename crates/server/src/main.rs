//! Itaverso live server. Placeholder for #50 (Axum + Tokio WebSocket with a FlatBuffers schema):
//! today it only answers `GET /healthz`.
//!
//! `ITAVERSO_ADDR` sets the listen address (default `127.0.0.1:8080`).

use axum::{Router, routing::get};

fn app() -> Router {
    Router::new().route("/healthz", get(|| async { "ok" }))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = std::env::var("ITAVERSO_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    eprintln!(
        "itaverso-server listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, app()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn healthz_answers_ok() {
        let res = app()
            .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = axum::body::to_bytes(res.into_body(), 64).await.unwrap();
        assert_eq!(&body[..], b"ok");
    }
}
