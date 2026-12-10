// 쓰기 요청의 Idempotency-Key를 저장해 같은 키 재요청에 같은 결과를 돌려준다 (STD-ARC-04).
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{auth::Actor, problem::problem, App};

const MAX_BODY: usize = 1024 * 1024;

pub async fn idempotency(State(app): State<App>, req: Request, next: Next) -> Response {
    let write = matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE);
    if !write || req.uri().path().contains("/internal/") {
        return next.run(req).await;
    }
    match run(app, req, next).await {
        Ok(response) => response,
        Err(p) => p.into_response(),
    }
}

/// 행위자를 범위에 넣어 다른 사용자가 저장된 응답을 재생하지 못하게 한다. URI는 길이 제한을 위해 해시한다.
fn scope(company: &str, actor: &str, method: &str, uri: &str, key: &str) -> String {
    let uri = hex::encode(Sha256::digest(uri.as_bytes()));
    format!("{company}:{actor}:{method}:{uri}:{key}")
}

/// 요청 본문과 If-Match-Version을 함께 해시한다.
fn request_hash(body: &[u8], version: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(body);
    hasher.update(b"\0");
    hasher.update(version.as_bytes());
    hex::encode(hasher.finalize())
}

/// 같은 범위의 기존 기록이 있을 때: 본문이 다르면 409, 처리 중이면 409, 완료면 저장 응답 재생(Ok).
fn replay(stored_hash: &str, state: &str, hash: &str) -> Result<(), crate::problem::Problem> {
    if stored_hash != hash {
        return Err(problem(409, "Idempotency conflict"));
    }
    if state != "COMPLETED" {
        return Err(problem(409, "Request in progress"));
    }
    Ok(())
}

async fn run(app: App, req: Request, next: Next) -> Result<Response, crate::problem::Problem> {
    let key = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|k| !k.is_empty() && k.len() <= 200)
        .ok_or_else(|| problem(400, "Idempotency-Key required"))?
        .to_owned();
    let (company, actor) = req.extensions().get::<Actor>().map(|a| (a.company_code.clone(), a.actor_id.clone())).ok_or_else(|| problem(401, "Unauthorized"))?;
    let scope = scope(&company, &actor, req.method().as_str(), &req.uri().to_string(), &key);
    let version = req.headers().get("if-match-version").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();

    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, MAX_BODY).await.map_err(|_| problem(413, "Payload too large"))?;
    let hash = request_hash(&bytes, &version);

    sqlx::query("delete from crm.idempotency_records where scope=$1 and expires_at < now()").bind(&scope).execute(&app.pool).await?;
    let existing: Option<(String, String, Option<i32>, Option<Value>)> =
        sqlx::query_as("select request_hash,state,status_code,response from crm.idempotency_records where scope=$1").bind(&scope).fetch_optional(&app.pool).await?;
    if let Some((stored_hash, state, status, response)) = existing {
        replay(&stored_hash, &state, &hash)?;
        let status = StatusCode::from_u16(status.unwrap_or(200) as u16).unwrap_or(StatusCode::OK);
        return Ok((status, [(header::CONTENT_TYPE, "application/json")], response.unwrap_or(Value::Null).to_string()).into_response());
    }
    let inserted = sqlx::query("insert into crm.idempotency_records(scope,request_hash,expires_at) values($1,$2,now() + interval '15 minutes') on conflict do nothing")
        .bind(&scope)
        .bind(&hash)
        .execute(&app.pool)
        .await?;
    if inserted.rows_affected() != 1 {
        return Err(problem(409, "Request in progress"));
    }

    let response = next.run(Request::from_parts(parts, Body::from(bytes))).await;
    if !response.status().is_success() {
        sqlx::query("delete from crm.idempotency_records where scope=$1 and state='PENDING'").bind(&scope).execute(&app.pool).await?;
        return Ok(response);
    }
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.map_err(|_| problem(500, "Response read failed"))?;
    let stored: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    sqlx::query("update crm.idempotency_records set state='COMPLETED',status_code=$2,response=$3,expires_at=now() + interval '24 hours' where scope=$1")
        .bind(&scope)
        .bind(i32::from(parts.status.as_u16()))
        .bind(stored)
        .execute(&app.pool)
        .await?;
    Ok(Response::from_parts(parts, Body::from(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_key_different_body_is_rejected() {
        let first = request_hash(br#"{"prospectName":"A"}"#, "");
        let other = request_hash(br#"{"prospectName":"B"}"#, "");
        assert_ne!(first, other);
        assert_eq!(replay(&first, "COMPLETED", &other).unwrap_err().status.as_u16(), 409);
        assert_eq!(replay(&first, "PENDING", &other).unwrap_err().status.as_u16(), 409);
    }

    #[test]
    fn same_key_same_body_replays_only_when_completed() {
        let h = request_hash(b"{}", "3");
        assert!(replay(&h, "COMPLETED", &h).is_ok());
        assert_eq!(replay(&h, "PENDING", &h).unwrap_err().status.as_u16(), 409);
        // If-Match-Version도 해시에 포함된다.
        assert_ne!(h, request_hash(b"{}", "4"));
    }

    #[test]
    fn scope_separates_actors() {
        assert_ne!(scope("1000", "u1", "POST", "/api/v1/leads", "k"), scope("1000", "u2", "POST", "/api/v1/leads", "k"));
        assert_ne!(scope("1000", "u1", "POST", "/api/v1/leads", "k"), scope("2000", "u1", "POST", "/api/v1/leads", "k"));
    }
}
