// RFC 9457 Problem Details 오류 응답과 JSON 입력 추출기를 제공한다.
use axum::{
    async_trait,
    extract::{rejection::JsonRejection, FromRequest, Request},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use serde_json::json;

#[derive(Debug)]
pub struct Problem {
    pub status: StatusCode,
    pub title: String,
    pub detail: Option<String>,
}

pub type ApiResult<T> = Result<T, Problem>;

pub fn problem(status: u16, title: impl Into<String>) -> Problem {
    Problem { status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR), title: title.into(), detail: None }
}

impl Problem {
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = self.status.as_u16();
        let mut body = json!({ "type": format!("https://ax.example/problems/crm-{status}"), "title": self.title, "status": status });
        if let Some(detail) = self.detail {
            body["detail"] = json!(detail);
        }
        (self.status, [(header::CONTENT_TYPE, "application/problem+json")], body.to_string()).into_response()
    }
}

impl From<sqlx::Error> for Problem {
    fn from(error: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &error {
            match db.code().as_deref() {
                Some("23505") => return problem(409, "Conflict").detail("duplicate key"),
                Some("23503") => return problem(409, "Conflict").detail("referenced record does not exist"),
                _ => {}
            }
        }
        tracing::error!(error = %error, "database error");
        problem(503, "Database unavailable")
    }
}

/// axum `Json` 거부 응답을 RFC 9457 400으로 바꾼다.
pub struct Body<T>(pub T);

#[async_trait]
impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = Problem;
    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Body(value)),
            Err(rejection) => Err(problem(400, "Invalid request").detail(match rejection {
                JsonRejection::JsonDataError(e) => e.body_text(),
                other => other.body_text(),
            })),
        }
    }
}
