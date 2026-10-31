#[tokio::main]
async fn main() {
    use axum::Router;
    use daybreak::app::*;
    use daybreak::env_parser::*;
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};
    use std::sync::{Arc, Mutex};

    // Getting Env Vars (IP & Port)
    let (site_addr, passphrase) = get_env_vars().unwrap();
    let addr: std::net::SocketAddr = site_addr.parse().unwrap();

    // Init SQLite DB on Startup
    let rsql = rusqlite::Connection::open("topology.db").expect("Failed to Open SQLite DB");
    rsql.pragma_update(None, "key", passphrase).unwrap();
    rsql.execute(
        "CREATE TABLE IF NOT EXISTS machines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            ip_address TEXT NOT NULL,
            mac_address TEXT NOT NULL,
            probe_port INTEGER NOT NULL DEFAULT 22,
            last_up INTEGER NOT NULL DEFAULT 0,
            last_state_change INTEGER NOT NULL DEFAULT 0,
            last_wake INTEGER NOT NULL DEFAULT 0
        )",
        [],
    )
    .unwrap();

    // Add New Columns To Existing Databases
    for (col, def) in [
        ("probe_port", "INTEGER NOT NULL DEFAULT 22"),
        ("last_up", "INTEGER NOT NULL DEFAULT 0"),
        ("last_state_change", "INTEGER NOT NULL DEFAULT 0"),
        ("last_wake", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        let have: i64 = rsql
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('machines') WHERE name = ?1",
                [col],
                |r| r.get(0),
            )
            .unwrap();
        if have == 0 {
            rsql.execute(&format!("ALTER TABLE machines ADD COLUMN {col} {def}"), [])
                .unwrap();
        }
    }

    // Wrapping Sqlite DB in Arc<Mutex> to Pass it Along Multiple Threads
    let db = Arc::new(Mutex::new(rsql));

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
                move || provide_context(db.clone()) // makes it available to server functions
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
