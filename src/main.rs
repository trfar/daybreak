mod env_parser;

#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use axum::Router;
    use daybreak::app::*;
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};

    // Getting Env Vars (IP & Port)
    let (ip, port, passphrase) = env_parser::get_env_vars().unwrap();
    let addr: std::net::SocketAddr = format!("{ip}:{port}").parse().unwrap();

    // Init SQLite DB on Startup
    let rsql = rusqlite::Connection::open("topology.db").unwrap();
    rsql.pragma_update(None, "key", passphrase).unwrap();
    rsql.execute(
        "CREATE TABLE IF NOT EXISTS machines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            ip_address TEXT NOT NULL,
            mac_address TEXT NOT NULL
        )",
        [],
    )
    .unwrap();

    // Reading Package Metadata in Cargo.toml
    let conf = get_configuration(None).unwrap();
    let leptos_options = conf.leptos_options;

    // Generate the list of routes in your Leptos App
    let routes = generate_route_list(App);

    // Register the Routes with Axum
    let app = Router::new()
        .leptos_routes(&leptos_options, routes, {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options);

    // Running with Axum
    log!("Listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}
