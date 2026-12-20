//! Integration test scaffolded into the generated project.

use super::ProjectType;
use std::fs;
use std::path::Path;

pub(super) fn create_test_file(path: &Path, p_type: ProjectType) -> std::io::Result<()> {
    let test_content = match p_type {
        ProjectType::Bare => r#"use toxi_testing::{TestRequest, TestResponse, test_router};
use toxi::prelude::*;

#[tokio::test]
async fn health_answers() {
    let mut router = Router::new();
    router.get("/health", || async { Response::json_val(json!({"status": "ok"})) });

    let mut server = test_router(router);
    let req = TestRequest::get("/health").build_toxi();
    let resp = server.call(req).await.unwrap();

    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
}
"#,
        ProjectType::Serverless => r##"// The Lambda path, without AWS: an API Gateway payload goes in, the
// reply the runtime would post back comes out.
use toxi::prelude::*;
use toxi::serverless::event::{self, Payload};
use toxi_testing::{test_router, TestResponse};

fn api_gateway_get(path: &str) -> toxi::json::Value {
    json!({
        "version": "2.0",
        "rawPath": path,
        "requestContext": {"http": {"method": "GET", "path": path}},
    })
}

#[tokio::test]
async fn health_answers_an_api_gateway_event() {
    let mut router = Router::new();
    router.get("/health", |_req: Request| async {
        Response::json_val(json!({"status": "ok"}))
    });

    let ev = api_gateway_get("/health");
    assert_eq!(event::detect(&ev), Some(Payload::HttpV2));
    let req = event::to_request(&ev, Payload::HttpV2).unwrap();

    let mut server = test_router(router);
    let resp = server.call(req).await.unwrap();
    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
}

#[test]
fn the_reply_is_shaped_the_way_api_gateway_wants_it() {
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/json"),
    );
    let out = event::from_response(
        http::StatusCode::OK,
        &headers,
        br#"{"status":"ok"}"#.to_vec(),
        Payload::HttpV2,
    );
    assert_eq!(out["statusCode"], 200);
    assert_eq!(out["isBase64Encoded"], false);
    assert_eq!(out["body"], r#"{"status":"ok"}"#);
}
"##,
        ProjectType::Microservice => r#"use toxi_testing::{test_router, TestRequest, TestResponse};
use toxi::prelude::*;

/// Liveness and readiness answer different questions, so a test that
/// treats them as one endpoint proves nothing.
#[tokio::test]
async fn liveness_is_not_readiness() {
    let mut router = Router::new();
    router.get("/healthz", |_req: Request| async {
        Response::json_val(json!({"status": "ok"}))
    });
    router.get("/readyz", |_req: Request| async {
        Response::json_val(json!({"ready": false}))
            .with_status(StatusCode::SERVICE_UNAVAILABLE)
    });

    let mut server = test_router(router);

    let resp = server
        .call(TestRequest::get("/healthz").build_toxi())
        .await
        .unwrap();
    assert!(TestResponse::from_toxi_response(resp).await.is_success());

    // Draining: still alive, must not be sent traffic.
    let resp = server
        .call(TestRequest::get("/readyz").build_toxi())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
}
"#,
        _ => r#"use toxi_testing::{TestRequest, TestResponse, test_router};
use toxi::prelude::*;

#[tokio::test]
async fn test_health_endpoint() {
    let mut router = Router::new();
    router.get("/", || async { Response::json_val(json!({"status": "ok"})) });

    let mut server = test_router(router);
    let req = TestRequest::get("/").build_toxi();
    let resp = server.call(req).await.unwrap();

    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
}
"#,
    };

    fs::write(path.join("tests/integration_test.rs"), test_content)
}
