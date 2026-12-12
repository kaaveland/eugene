//! Adds an `X-Route` response header carrying the route pattern that handled the request.
//!
//! The header value is the pattern as registered with the router (e.g. `/eugene/app/lint.json`,
//! or `/items/{id}` for parameterized routes), never the concrete request path, so it is safe to
//! log and can be used to group requests by endpoint.

use axum::extract::{MatchedPath, Request};
use axum::http::HeaderValue;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::Router;

pub const X_ROUTE: &str = "x-route";

async fn set_route_header(req: Request, next: Next) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .and_then(|matched| HeaderValue::from_str(matched.as_str()).ok());
    let mut response = next.run(req).await;
    if let Some(route) = route {
        response.headers_mut().insert(X_ROUTE, route);
    }
    response
}

/// Adds the `X-Route` header to every response from a matched route in `router`.
///
/// Must be applied after all `nest(...)`/`route(...)` calls, so that it covers every route and
/// sees the full pattern including nested prefixes. It is added with `route_layer`, so requests
/// that match no route (the 404 fallback) do not get the header. Any `route_layer`s applied after
/// this one run outside it and their responses will not carry the header.
pub fn with_route_header(router: Router) -> Router {
    router.route_layer(middleware::from_fn(set_route_header))
}
