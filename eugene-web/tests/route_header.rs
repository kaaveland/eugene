use axum::body::Body;
use axum::extract::Path;
use axum::http::{Request, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tower::ServiceExt;

use eugene_web::webapp;
use eugene_web::webapp::route_header::{with_route_header, X_ROUTE};

async fn send(app: Router, request: Request<Body>) -> Response {
    app.oneshot(request).await.unwrap()
}

fn get_req(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn x_route(response: &Response) -> Option<&str> {
    response.headers().get(X_ROUTE).map(|v| v.to_str().unwrap())
}

/// A router shaped like the real app, but with path parameters and an error handler.
fn test_app() -> Router {
    async fn day(Path((_y, _m, _d)): Path<(u16, u8, u8)>) -> &'static str {
        "ok"
    }
    async fn fails() -> Result<&'static str, webapp::error::WebAppError> {
        Err(anyhow::anyhow!("boom").into())
    }
    async fn teapot() -> StatusCode {
        StatusCode::IM_A_TEAPOT
    }
    let inner = Router::new()
        .route("/hot-spots/{year}/{month}/{day}", get(day))
        .route("/fails", get(fails))
        .route("/teapot", get(teapot));
    with_route_header(Router::new().nest("/api", inner))
}

#[tokio::test]
async fn path_parameters_give_the_pattern_not_the_path() {
    let response = send(test_app(), get_req("/api/hot-spots/2026/10/12")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        x_route(&response),
        Some("/api/hot-spots/{year}/{month}/{day}")
    );
}

#[tokio::test]
async fn path_extractor_rejection_still_sets_header() {
    let response = send(test_app(), get_req("/api/hot-spots/not-a-year/10/12")).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        x_route(&response),
        Some("/api/hot-spots/{year}/{month}/{day}")
    );
}

#[tokio::test]
async fn nested_routes_include_the_prefix() {
    let response = send(webapp::app(), get_req("/eugene/app/random.sql")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(x_route(&response), Some("/eugene/app/random.sql"));
}

#[tokio::test]
async fn unknown_path_is_404_without_header() {
    for uri in ["/does-not-exist", "/eugene/app/nope", "/api/hot-spots/2026"] {
        let app = if uri.starts_with("/api") {
            test_app()
        } else {
            webapp::app()
        };
        let response = send(app, get_req(uri)).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(x_route(&response), None, "{uri}");
    }
}

#[tokio::test]
async fn method_not_allowed_still_has_header() {
    // The path matched a route, only the method did not.
    let response = send(webapp::app(), get_req("/eugene/app/lint.json")).await;
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(x_route(&response), Some("/eugene/app/lint.json"));
}

#[tokio::test]
async fn handler_error_statuses_still_set_header() {
    let response = send(test_app(), get_req("/api/fails")).await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(x_route(&response), Some("/api/fails"));

    let response = send(test_app(), get_req("/api/teapot")).await;
    assert_eq!(response.status(), StatusCode::IM_A_TEAPOT);
    assert_eq!(x_route(&response), Some("/api/teapot"));
}

#[tokio::test]
async fn rejected_request_body_still_sets_header() {
    let request = Request::post("/eugene/app/lint.json")
        .header("content-type", "application/json")
        .body(Body::from("not json"))
        .unwrap();
    let response = send(webapp::app(), request).await;
    assert!(response.status().is_client_error());
    assert_eq!(x_route(&response), Some("/eugene/app/lint.json"));
}

#[tokio::test]
async fn too_large_body_still_sets_header() {
    let body = "x".repeat(1024 * 101);
    let request = Request::post("/eugene/app/lint.raw")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap();
    let response = send(webapp::app(), request).await;
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(x_route(&response), Some("/eugene/app/lint.raw"));
}

#[tokio::test]
async fn lint_endpoint_sets_header() {
    let request = Request::post("/eugene/app/lint.raw")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("create index foo on bar(baz);"))
        .unwrap();
    let response = send(webapp::app(), request).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(x_route(&response), Some("/eugene/app/lint.raw"));
}
