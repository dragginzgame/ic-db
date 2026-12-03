//! Shared loopback browser host for the fixture and compiled catalogs.
use axum::{
    Router,
    http::{HeaderMap, StatusCode},
    routing::get,
};
use tower_http::services::ServeDir;

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("listen for termination");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Mode {
    Browser,
    Desktop,
    Serve,
}

pub(crate) async fn serve(
    listener: tokio::net::TcpListener,
    routes: Router,
    mode: Mode,
) -> Result<(), Box<dyn std::error::Error>> {
    let assets = if let Some(directory) = std::env::var_os("IC_DB_EXPLORER_UI") {
        Router::new().fallback_service(ServeDir::new(directory))
    } else {
        Router::new()
            .route(
                "/",
                get(async || axum::response::Html(include_str!("../bundle/index.html"))),
            )
            .route(
                "/assets/app.js",
                get(async || {
                    (
                        [("content-type", "text/javascript")],
                        include_str!("../bundle/assets/app.js"),
                    )
                }),
            )
            .route(
                "/assets/index.css",
                get(async || {
                    (
                        [("content-type", "text/css")],
                        include_str!("../bundle/assets/index.css"),
                    )
                }),
            )
    };
    let address = listener.local_addr()?.to_string();
    let url = format!("http://{address}/");
    let app = routes.merge(assets).layer(axum::middleware::from_fn(
        move |headers: HeaderMap, req: axum::extract::Request, next: axum::middleware::Next| {
            let address = address.clone();
            async move {
                if headers.get("host").and_then(|h| h.to_str().ok()) != Some(address.as_str()) {
                    return Err(StatusCode::BAD_REQUEST);
                }
                Ok(next.run(req).await)
            }
        },
    ));
    println!("IC DB Explorer  {url}");
    let mut desktop = None;
    match mode {
        Mode::Browser => {
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            if let Err(error) = std::process::Command::new(opener).arg(&url).spawn() {
                eprintln!("Could not launch the browser ({error}). Open {url}");
            }
        }
        Mode::Desktop => {
            desktop = Some(
                tokio::process::Command::new(std::env::current_exe()?.with_file_name(format!(
                    "ic-db-explorer-desktop{}",
                    std::env::consts::EXE_SUFFIX
                )))
                .arg(listener.local_addr()?.port().to_string())
                .kill_on_drop(true)
                .spawn()?,
            )
        }
        Mode::Serve => (),
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            if let Some(mut child) = desktop {
                tokio::select! { _ = shutdown() => {}, _ = child.wait() => {} }
            } else {
                shutdown().await
            }
        })
        .await?;
    Ok(())
}
