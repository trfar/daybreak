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

    // Register the Routes with Axum
    let app = Router::new()
        .leptos_routes_with_context(
            &leptos_options,
            routes,
            {
                move || provide_context(topo.clone()) // makes it available to server functions
            },
            {
                let leptos_options = leptos_options.clone();
                move || shell(leptos_options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options)
        .layer(axum::middleware::from_fn(revalidate))
        .layer(tower_http::compression::CompressionLayer::new());

    // Running with Axum
    log!("Listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}
