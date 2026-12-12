use axum::routing::{get, post};
use axum::Router;
use eugene::hint_data::ALL;
use eugene::lints::rules;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;

pub mod error;
pub mod index;
pub mod lint_html;
pub mod lint_json;
pub mod lint_raw;
pub mod requestlog;
pub mod route_header;
pub mod templates;

async fn random_sql() -> Result<impl axum::response::IntoResponse, error::WebAppError> {
    loop {
        let n: usize = rand::random();
        let choice = n % ALL.len();
        let id = ALL[choice].id;
        if rules::all_rules().any(|r| r.id() == id) {
            return Ok(ALL[choice].bad_example);
        }
    }
}

pub fn routes() -> Router {
    Router::new()
        .route("/", get(index::render_index))
        .route("/lint.html", post(lint_html::lint_html))
        .route("/lint.json", post(lint_json::json_lint_handler))
        .route("/lint.raw", post(lint_raw::raw_lint_handler))
        .route("/random.sql", get(random_sql))
}

/// The complete application, as served by the `eugene-web` binary.
pub fn app() -> Router {
    let logger = tower_http::trace::TraceLayer::new_for_http()
        .on_request(requestlog::log_request)
        .on_response(requestlog::log_response);

    // The body limit is a route layer *inside* the X-Route layer, so that 413 responses
    // for matched routes still carry the X-Route header.
    let router = Router::new()
        .nest("/eugene/app", routes())
        .route_layer(RequestBodyLimitLayer::new(1024 * 100));

    route_header::with_route_header(router).layer(logger).layer(
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any),
    )
}
