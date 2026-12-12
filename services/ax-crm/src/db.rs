// 감사 로그, Outbox 이벤트, JSON 행 변환과 입력 검증 공통 함수를 제공한다.
use axum::http::HeaderMap;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{json, Map, Value};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{auth::Actor, problem::{problem, ApiResult}};

pub fn new_id() -> Uuid {
    Uuid::now_v7()
}

/// `to_jsonb(row)`의 snake_case 키를 계약(OpenAPI)의 camelCase로 바꾼다. 중첩 객체·배열(견적 라인, 배정·전환 응답, JSONB 값 포함)까지 재귀로 바꾼다.
pub fn camel(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| {
                    let mut out = String::with_capacity(k.len());
                    let mut upper = false;
                    for c in k.chars() {
                        if c == '_' {
                            upper = true;
                        } else if upper {
                            out.extend(c.to_uppercase());
                            upper = false;
                        } else {
                            out.push(c);
                        }
                    }
                    (out, camel(v))
                })
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(camel).collect()),
        other => other,
    }
}

/// 테이블별 JSON 행 표현식. 금액·신뢰도는 정밀도 보존을 위해 문자열로 내보낸다.
pub const ROW: &str = "to_jsonb(t)";
pub const OPP_ROW: &str = "to_jsonb(t) || jsonb_build_object('expected_amount', t.expected_amount::text, 'fx_rate', t.fx_rate::text, 'expected_amount_krw', t.expected_amount_krw::text)";
pub const INSIGHT_ROW: &str = "to_jsonb(t) || jsonb_build_object('confidence', t.confidence::text)";

pub async fn audit(ex: impl PgExecutor<'_>, actor: &Actor, action: &str, resource: &str, id: Uuid, reason: Option<&str>) -> ApiResult<()> {
    sqlx::query("insert into crm.audit_logs(id,actor_id,roles,action,resource,resource_id,company_code,reason,trace_id) values($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(new_id())
        .bind(&actor.actor_id)
        .bind(json!(actor.roles))
        .bind(action)
        .bind(resource)
        .bind(id.to_string())
        .bind(&actor.company_code)
        .bind(reason)
        .bind(&actor.trace_id)
        .execute(ex)
        .await?;
    Ok(())
}

/// CloudEvents 1.0 봉투를 Outbox에 같은 트랜잭션으로 적재한다 (STD-ARC-05).
pub async fn event(ex: impl PgExecutor<'_>, kind: &str, data: Value) -> ApiResult<()> {
    let id = new_id();
    let time = Utc::now();
    let payload = json!({ "specversion": "1.0", "id": id, "source": "/domains/crm", "type": kind, "time": time, "datacontenttype": "application/json", "data": data });
    sqlx::query("insert into crm.outbox(id,type,source,time,payload) values($1,$2,'/domains/crm',$3,$4)")
        .bind(id)
        .bind(kind)
        .bind(time)
        .bind(payload)
        .execute(ex)
        .await?;
    Ok(())
}

pub fn version(headers: &HeaderMap) -> ApiResult<i32> {
    headers
        .get("if-match-version")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|v| *v >= 1)
        .ok_or_else(|| problem(400, "Invalid If-Match-Version").detail("If-Match-Version must be a positive integer"))
}

// ---------- 입력 검증 (신뢰 경계) ----------

fn bad(detail: String) -> crate::problem::Problem {
    problem(400, "Invalid request").detail(detail)
}

pub fn text(name: &str, value: &str, min: usize, max: usize) -> ApiResult<()> {
    let len = value.chars().count();
    if len < min || len > max || (min > 0 && value.trim().is_empty()) {
        return Err(bad(format!("{name} must be {min}..{max} characters")));
    }
    Ok(())
}

pub fn opt_text(name: &str, value: &Option<String>, max: usize) -> ApiResult<()> {
    value.as_deref().map_or(Ok(()), |v| text(name, v, 0, max))
}

pub fn one_of(name: &str, value: &str, allowed: &[&str]) -> ApiResult<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(bad(format!("{name} must be one of {}", allowed.join(", "))))
    }
}

pub fn email(value: &Option<String>) -> ApiResult<()> {
    let Some(v) = value else { return Ok(()) };
    let ok = v.len() <= 320 && !v.contains(char::is_whitespace) && v.split_once('@').is_some_and(|(l, d)| !l.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.'));
    if ok { Ok(()) } else { Err(bad("email must be an email".into())) }
}

/// `^\d{1,14}(\.\d{1,4})?$` 금액 문자열.
pub fn amount(value: &Option<String>) -> ApiResult<()> {
    let Some(v) = value else { return Ok(()) };
    let (int, frac) = v.split_once('.').map_or((v.as_str(), None), |(i, f)| (i, Some(f)));
    let digits = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit());
    if digits(int, 14) && frac.is_none_or(|f| digits(f, 4)) { Ok(()) } else { Err(bad("expectedAmount must be a decimal string".into())) }
}

pub fn currency(value: &str) -> ApiResult<String> {
    if value.len() == 3 && value.bytes().all(|b| b.is_ascii_alphabetic()) { Ok(value.to_ascii_uppercase()) } else { Err(bad("currency must be 3 letters".into())) }
}

/// ISO 날짜 또는 일시 문자열을 검증한다.
pub fn iso_date(name: &str, value: &str) -> ApiResult<()> {
    if DateTime::parse_from_rfc3339(value).is_ok() || NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok() {
        Ok(())
    } else {
        Err(bad(format!("{name} must be an ISO 8601 date string")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_keys() {
        assert_eq!(camel(json!({"company_code":"1","expected_amount":"1.0","id":1})), json!({"companyCode":"1","expectedAmount":"1.0","id":1}));
        // 중첩 객체·배열 안의 키도 변환한다.
        assert_eq!(camel(json!({"items":[{"item_id":1,"lines":[{"unit_price":"1"}]}],"lead":{"owner_id":"u"}})),
            json!({"items":[{"itemId":1,"lines":[{"unitPrice":"1"}]}],"lead":{"ownerId":"u"}}));
    }

    #[test]
    fn validators() {
        assert!(amount(&Some("12.3456".into())).is_ok());
        assert!(amount(&Some("12.34567".into())).is_err());
        assert!(amount(&Some("-1".into())).is_err());
        assert!(email(&Some("a@b.co".into())).is_ok());
        assert!(email(&Some("a@b".into())).is_err());
        assert_eq!(currency("krw").unwrap(), "KRW");
        assert!(iso_date("d", "2026-12-10").is_ok());
        assert!(iso_date("d", "2026-12-10T01:02:03Z").is_ok());
        assert!(iso_date("d", "tomorrow").is_err());
        assert!(text("n", " ", 1, 10).is_err());
    }
}
