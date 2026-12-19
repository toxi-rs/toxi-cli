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
        ProjectType::Serverless => r#"use toxi_testing::{TestRequest, TestResponse, test_router};
use toxi::prelude::*;

#[tokio::test]
async fn test_health_endpoint() {
    let mut router = Router::new();
    router.get("/", |_req: Request| async {
        Ok(Response::json_val(json!({"status": "ok"})))
    });

    let mut server = test_router(router);
    let req = TestRequest::get("/").build_toxi();
    let resp = server.call(req).await.unwrap();

    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
}
"#,
        ProjectType::Microservice => r#"use toxi_testing::{TestRequest, TestResponse, test_router};
use toxi::prelude::*;

#[tokio::test]
async fn test_health_check() {
    let mut router = Router::new();
    router.get("/health", |_req: Request| async {
        Ok(Response::json_val(json!({"status": "ok"})))
    });

    let mut server = test_router(router);
    let req = TestRequest::get("/health").build_toxi();
    let resp = server.call(req).await.unwrap();
    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
}

#[tokio::test]
async fn test_status_endpoint() {
    let mut router = Router::new();
    router.get("/api/v1/status", |_req: Request| async {
        Ok(Response::json_val(json!({
            "service": "microservice",
            "status": "ok"
        })))
    });

    let mut server = test_router(router);
    let req = TestRequest::get("/api/v1/status").build_toxi();
    let resp = server.call(req).await.unwrap();
    let test_resp = TestResponse::from_toxi_response(resp).await;
    assert!(test_resp.is_success());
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
