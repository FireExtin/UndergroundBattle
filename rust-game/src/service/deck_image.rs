use crate::deck_image::{match_output, ImageImport, PROMPT};
use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;

use super::ApiError;

const MAX_IMAGE: usize = 6 * 1024 * 1024;
const MAX_REPLY: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(40);
const RATE_WINDOW: Duration = Duration::from_secs(60);

struct Vision {
    url: reqwest::Url,
    key: String,
    model: String,
    client: reqwest::Client,
    active: Semaphore,
    rate: Mutex<(Instant, usize)>,
}

impl Vision {
    fn new(url: reqwest::Url, key: String, model: String) -> Self {
        Self {
            url,
            key,
            model,
            client: reqwest::Client::builder()
                .timeout(TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap(),
            active: Semaphore::new(2),
            rate: Mutex::new((Instant::now(), 0)),
        }
    }

    fn from_env() -> Option<Self> {
        let url = reqwest::Url::parse(&std::env::var("VISION_API_URL").ok()?).ok()?;
        let key = std::env::var("VISION_API_KEY").ok()?;
        let model = std::env::var("VISION_MODEL").ok()?;
        (url.scheme() == "https" && !key.trim().is_empty() && !model.trim().is_empty())
            .then(|| Self::new(url, key, model))
    }

    fn admit(&self) -> bool {
        let mut rate = self.rate.lock().unwrap();
        if rate.0.elapsed() >= RATE_WINDOW {
            *rate = (Instant::now(), 0);
        }
        if rate.1 >= 30 {
            return false;
        }
        rate.1 += 1;
        true
    }
}

fn error(status: StatusCode, message: &str) -> ApiError {
    ApiError {
        status,
        error: "deck_image_import".into(),
        message: message.into(),
        view: None,
    }
}

fn upstream_error() -> ApiError {
    error(StatusCode::BAD_GATEWAY, "识图服务暂不可用，请稍后重试。")
}

fn upstream_connection(error: reqwest::Error) -> ApiError {
    if error.is_timeout() {
        self::error(StatusCode::GATEWAY_TIMEOUT, "识图超时，请重试或裁剪截图。")
    } else {
        upstream_error()
    }
}

async fn import_image(
    State(vision): State<Option<Arc<Vision>>>,
    request: Request,
) -> Result<Json<ImageImport>, ApiError> {
    let vision =
        vision.ok_or_else(|| error(StatusCode::SERVICE_UNAVAILABLE, "识图导入尚未配置。"))?;
    let too_large = || error(StatusCode::PAYLOAD_TOO_LARGE, "图片不能超过 6 MB。");
    if request
        .headers()
        .get("content-length")
        .and_then(|n| n.to_str().ok())
        .and_then(|n| n.parse::<usize>().ok())
        .is_some_and(|n| n > MAX_IMAGE)
    {
        return Err(too_large());
    }
    let _slot = vision
        .active
        .try_acquire()
        .map_err(|_| error(StatusCode::TOO_MANY_REQUESTS, "识图请求过多，请稍后重试。"))?;
    let bytes = tokio::time::timeout(TIMEOUT, to_bytes(request.into_body(), MAX_IMAGE))
        .await
        .map_err(|_| error(StatusCode::REQUEST_TIMEOUT, "上传超时，请重试。"))?
        .map_err(|e| {
            if std::error::Error::source(&e)
                .is_some_and(|s| s.is::<http_body_util::LengthLimitError>())
            {
                too_large()
            } else {
                error(StatusCode::BAD_REQUEST, "无法读取图片，请重新上传。")
            }
        })?;
    let mime = if bytes.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "请上传 JPEG、PNG 或 WebP 图片。",
        ));
    };
    if !vision.admit() {
        return Err(error(
            StatusCode::TOO_MANY_REQUESTS,
            "识图请求过多，请稍后重试。",
        ));
    }
    let mut response = vision.client.post(vision.url.clone()).bearer_auth(&vision.key).json(&json!({
        "model": vision.model,
        "max_tokens": 1024,
        "temperature": 0.1,
        "messages": [{"role":"user","content":[
            {"type":"image_url","image_url":{"url":format!("data:{mime};base64,{}", STANDARD.encode(bytes))}},
            {"type":"text","text":PROMPT}
        ]}]
    })).send().await.map_err(upstream_connection)?;
    if !response.status().is_success() {
        return Err(upstream_error());
    }
    let mut reply = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(upstream_connection)? {
        if reply.len() + chunk.len() > MAX_REPLY {
            return Err(upstream_error());
        }
        reply.extend_from_slice(&chunk);
    }
    let content: Value = serde_json::from_slice(&reply).map_err(|_| upstream_error())?;
    let result = content
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .and_then(match_output)
        .ok_or_else(|| {
            error(
                StatusCode::BAD_GATEWAY,
                "识图结果无法读取，请裁剪至牌组区域后重试。",
            )
        })?;
    Ok(Json(result))
}

fn routes_with(vision: Option<Vision>) -> Router {
    Router::new()
        .route("/api/deck/import-image", post(import_image))
        .with_state(vision.map(Arc::new))
}

pub(super) fn routes() -> Router {
    routes_with(Vision::from_env())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    async fn upload(router: Router, bytes: Vec<u8>) -> axum::response::Response {
        router
            .oneshot(
                Request::post("/api/deck/import-image")
                    .body(Body::from(bytes))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn image_import_calls_upstream_and_matches_reply() {
        let mock = Router::new().route("/", post(|headers: axum::http::HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer test-only");
            assert_eq!(body["model"], "test-model");
            assert_eq!(body.pointer("/messages/0/content/0/image_url/url").unwrap(), "data:image/jpeg;base64,/9j/");
            Json(json!({"choices":[{"message":{"content":"{\"society\":null,\"cards\":[{\"name\":\"ＪＣ００１\",\"count\":2},{\"name\":\"???\",\"count\":1}]}"} }]}))
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        let server = tokio::spawn(async {
            axum::serve(listener, mock).await.unwrap();
        });
        let routes = routes_with(Some(Vision::new(
            url,
            "test-only".into(),
            "test-model".into(),
        )));
        let response = upload(routes, vec![0xff, 0xd8, 0xff]).await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), MAX_REPLY).await.unwrap();
        let result: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(result["cards"], json!([{"cardId":"JC001","count":2}]));
        assert_eq!(result["warnings"].as_array().unwrap().len(), 1);
        server.abort();
    }

    #[tokio::test]
    async fn rejects_unconfigured_oversized_and_non_images() {
        assert_eq!(
            upload(routes_with(None), vec![]).await.status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        let vision = Vision::new(
            "https://example.invalid".parse().unwrap(),
            "test-only".into(),
            "test-model".into(),
        );
        let routes = routes_with(Some(vision));
        assert_eq!(
            upload(routes.clone(), vec![0; MAX_IMAGE + 1])
                .await
                .status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            upload(routes, vec![0; 40]).await.status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
    }
}
