#[tokio::main]
async fn main() {
    use axum::Router;
    use daybreak::app::*;
    use daybreak::env_parser::*;
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};
    use std::sync::{Arc, Mutex};

    // Getting Env Var (IP & Port)
    let site_addr = get_env_vars().expect("failed to read IP/port env vars");
    let addr: std::net::SocketAddr = site_addr
        .parse()
        .expect("IP/port env vars are not a valid socket address");

    // Load Machine Topology From Json (Fresh Installs Start With An Empty List)
    let topo = daybreak::server::load_topo();

    // Wrapping Topology In Arc<Mutex> To Pass It Along Multiple Threads
    let topo = Arc::new(Mutex::new(topo));

    // Server-Side Cache Of The Last Probe Round. check_machines Serves It
    // Instantly And Refreshes It In The Background, So No Browser Ever Waits
    // On The Slowest Probe.
    let cache = Arc::new(Mutex::new(daybreak::server::FleetCache::default()));

    // Warm The Cache At Boot So The First Visitor Gets Real Data Right Away
    daybreak::server::spawn_probe_round(topo.clone(), cache.clone());

    // Reading Package Metadata in Cargo.toml
    let conf = get_configuration(None).unwrap();
    let leptos_options = conf.leptos_options;

    // Generate the list of routes in your Leptos App
    let routes = generate_route_list(App);

    // Wasm And Glue Are Rebuilt In Place At /pkg On Every Build.
    // Force Revalidation So Browsers Never Hydrate Against A Stale Build
    async fn revalidate(
        req: axum::extract::Request,
        next: axum::middleware::Next,
    ) -> axum::response::Response {
        let mut res = next.run(req).await;
        if res
            .headers()
            .get(axum::http::header::CACHE_CONTROL)
            .is_none()
        {
            res.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("no-cache"),
            );
        }
        res
    }

    // Per-IP Sliding-Window Limiter For The /api Server-Function Endpoints.
    // The API Has No Auth (Tailscale Is The Access Control), So This Only
    // Stops A Flood — One Browser Tab Polls check_machines Every 10s, And
    // RATE_MAX Leaves Room For Many Tabs While Still Capping Packet Bursts
    // From wol_machine.
    let limiter = std::sync::Arc::new(RateLimiter::default());

    // Register the Routes with Axum
    let app = Router::new()
        .route(
            "/healthz",
            axum::routing::get(|| async { axum::http::StatusCode::OK }),
        )
        .leptos_routes_with_context(
            &leptos_options,
            routes,
            {
                let (t, c) = (topo.clone(), cache.clone());
                move || {
                    // Makes Both Available To Server Functions
                    provide_context(t.clone());
                    provide_context(c.clone());
                }
            },
            {
                let leptos_options = leptos_options.clone();
                move || shell(leptos_options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options)
        .layer(axum::middleware::from_fn_with_state(
            limiter,
            rate_limit,
        ))
        .layer(axum::middleware::from_fn(revalidate))
        .layer(tower_http::compression::CompressionLayer::new());

    // Running with Axum
    log!("Listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .unwrap();
}

// Sliding-Window Request Counter, Keyed By Client IP
#[derive(Default)]
struct RateLimiter {
    hits: std::sync::Mutex<std::collections::HashMap<std::net::IpAddr, Vec<std::time::Instant>>>,
}

const RATE_WINDOW: std::time::Duration = std::time::Duration::from_secs(10);
const RATE_MAX: usize = 30;

// Record One Hit For The IP And Report Whether It Is Still Under The Limit.
// Sync On Purpose: A std MutexGuard Is Never Send, So It Must Not Exist In
// An Async Fn That Awaits Elsewhere.
fn allow_request(limiter: &RateLimiter, ip: std::net::IpAddr) -> bool {
    let now = std::time::Instant::now();
    let mut hits = limiter.hits.lock().unwrap();
    let entry = hits.entry(ip).or_default();
    entry.retain(|t| now.duration_since(*t) < RATE_WINDOW);
    if entry.len() >= RATE_MAX {
        return false;
    }
    entry.push(now);
    // Sweep Idle Entries So The Map Does Not Grow Without Bound
    if hits.len() > 4096 {
        hits.retain(|_, v| v.iter().any(|t| now.duration_since(*t) < RATE_WINDOW));
    }
    true
}

async fn rate_limit(
    axum::extract::State(limiter): axum::extract::State<std::sync::Arc<RateLimiter>>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    // Only The Server-Function Endpoints Are Limited; Pages And /healthz Are Not
    if !req.uri().path().starts_with("/api/") {
        return next.run(req).await;
    }
    let Some(ip) = req
        .extensions()
        .get::<axum::extract::connect_info::ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0.ip())
    else {
        return next.run(req).await;
    };
    if !allow_request(&limiter, ip) {
        return (
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            "Too Many Requests",
        )
            .into_response();
    }
    next.run(req).await
}
