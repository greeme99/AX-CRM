// D4 환율표: CRM 관리자 일자별 KRW 환율 입력·조회와 저장 시점 환율 고정.
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{audit, camel, currency, new_id},
    problem::{problem, ApiResult, Body},
    sales::{out, page, Q},
    App,
};

const BASE: &str = "KRW";
const RATE_ROW: &str = "to_jsonb(t) || jsonb_build_object('rate_to_krw', t.rate_to_krw::text)";
/// `s`(대상 행)의 통화에 대해 저장일 이전 가장 최근 환율을 고른다. KRW는 1.
const RATE_PICK: &str = "cross join lateral (select 1::numeric as rate, current_date as rate_date where s.currency='KRW' union all (select e.rate_to_krw, e.rate_date from crm.exchange_rates e where e.company_code=s.company_code and e.currency=s.currency and e.rate_date<=current_date order by e.rate_date desc limit 1) limit 1) r";

fn rate_missing() -> crate::problem::Problem {
    problem(422, "Exchange rate not found")
        .detail("register a KRW exchange rate for the currency on or before today")
}

/// Opportunity의 환율·환율일·KRW 환산액을 현재 통화·금액 기준으로 고정한다.
pub async fn fix_opportunity(conn: &mut PgConnection, id: Uuid) -> ApiResult<()> {
    let fixed: Option<Uuid> = sqlx::query_scalar(&format!("update crm.opportunities o set fx_rate=r.rate, fx_rate_date=r.rate_date, expected_amount_krw=round(o.expected_amount*r.rate, 4) from crm.opportunities s {RATE_PICK} where o.id=$1 and s.id=o.id returning o.id"))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    fixed.map(|_| ()).ok_or_else(rate_missing)
}

/// 파트너 견적의 환율·환율일·라인 합계 KRW 환산액을 고정한다.
pub async fn fix_quote(conn: &mut PgConnection, id: Uuid) -> ApiResult<()> {
    let fixed: Option<Uuid> = sqlx::query_scalar(&format!("update crm.partner_quotes q set fx_rate=r.rate, fx_rate_date=r.rate_date, total_amount_krw=round(coalesce((select sum(l.quantity*l.unit_price) from crm.partner_quote_lines l where l.quote_id=q.id), 0)*r.rate, 4) from crm.partner_quotes s {RATE_PICK} where q.id=$1 and s.id=q.id returning q.id"))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    fixed.map(|_| ()).ok_or_else(rate_missing)
}

/// 파트너 MDF 신청액의 환율·환율일·KRW 환산액을 고정한다.
pub async fn fix_mdf(conn: &mut PgConnection, id: Uuid) -> ApiResult<()> {
    let fixed: Option<Uuid> = sqlx::query_scalar(&format!("update crm.partner_mdf_requests m set fx_rate=r.rate, fx_rate_date=r.rate_date, requested_amount_krw=round(m.requested_amount*r.rate, 4) from crm.partner_mdf_requests s {RATE_PICK} where m.id=$1 and s.id=m.id returning m.id"))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    fixed.map(|_| ()).ok_or_else(rate_missing)
}

/// 양수 decimal 문자열(정수 12자리, 소수 6자리 이내)만 허용한다.
fn rate(value: &str) -> ApiResult<()> {
    let (int, frac) = value
        .split_once('.')
        .map_or((value, None), |(i, f)| (i, Some(f)));
    let digits = |s: &str, max: usize| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit())
    };
    let positive = value.bytes().any(|b| (b'1'..=b'9').contains(&b));
    if digits(int, 12) && frac.is_none_or(|f| digits(f, 6)) && positive {
        Ok(())
    } else {
        Err(problem(400, "Invalid request").detail("rateToKrw must be a positive decimal string"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RateInput {
    rate_to_krw: String,
}

pub async fn list(
    State(a): State<App>,
    actor: Actor,
    q: Q,
) -> ApiResult<Response> {
    actor.read()?;
    let cur = q.0.get("currency").map(|c| currency(c)).transpose()?;
    let (page_no, size) = page(&q.0);
    let offset = (page_no - 1) * size;
    let filter = "t.company_code=$1 and ($2::text is null or t.currency=$2)";
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.exchange_rates t where {filter}"))
        .bind(&actor.company_code).bind(&cur).fetch_one(&a.pool).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!("select {RATE_ROW} from crm.exchange_rates t where {filter} order by t.currency, t.rate_date desc limit $3 offset $4"))
        .bind(&actor.company_code).bind(&cur).bind(size).bind(offset).fetch_all(&a.pool).await?;
    out(StatusCode::OK, json!({"items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total}))
}

pub async fn put(
    State(a): State<App>,
    actor: Actor,
    Path((cur, rate_date)): Path<(String, NaiveDate)>,
    Body(input): Body<RateInput>,
) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    let cur = currency(&cur)?;
    if cur == BASE {
        return Err(problem(400, "Invalid request").detail("KRW is the base currency"));
    }
    rate(&input.rate_to_krw)?;
    let mut tx = a.pool.begin().await?;
    let row: Value = sqlx::query_scalar(&format!("insert into crm.exchange_rates as t(id,company_code,currency,rate_date,rate_to_krw,updated_by) values($1,$2,$3,$4,$5::numeric,$6) on conflict (company_code,currency,rate_date) do update set rate_to_krw=excluded.rate_to_krw, updated_by=excluded.updated_by, updated_at=now() returning {RATE_ROW}"))
        .bind(new_id()).bind(&actor.company_code).bind(&cur).bind(rate_date).bind(&input.rate_to_krw).bind(&actor.actor_id)
        .fetch_one(&mut *tx)
        .await?;
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .and_then(|v| Uuid::parse_str(v).ok())
        .unwrap_or_default();
    let reason = format!("{cur} {rate_date} {}", input.rate_to_krw);
    audit(
        &mut *tx,
        &actor,
        "EXCHANGE_RATE_SET",
        "ExchangeRate",
        id,
        Some(&reason),
    )
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkRateRow {
    currency: String,
    rate_date: NaiveDate,
    rate_to_krw: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkRateInput {
    rows: Vec<BulkRateRow>,
}

async fn upsert_batch(
    a: &App,
    actor: &Actor,
    rows: &[BulkRateRow],
    source_tag: &str,
    audit_action: &str,
) -> ApiResult<Response> {
    if rows.is_empty() || rows.len() > 500 {
        return Err(problem(400, "Invalid request").detail("rows must contain 1..500 items"));
    }
    let mut tx = a.pool.begin().await?;
    let mut applied = 0i64;
    let mut skipped_krw = 0i64;
    for r in rows {
        let cur = currency(&r.currency)?;
        if cur == BASE {
            skipped_krw += 1;
            continue;
        }
        rate(&r.rate_to_krw)?;
        let by = format!("{source_tag}:{}", actor.actor_id);
        let by_trunc: String = by.chars().take(100).collect();
        sqlx::query(
            "insert into crm.exchange_rates(id,company_code,currency,rate_date,rate_to_krw,updated_by) \
             values($1,$2,$3,$4,$5::numeric,$6) \
             on conflict (company_code,currency,rate_date) do update \
             set rate_to_krw=excluded.rate_to_krw, updated_by=excluded.updated_by, updated_at=now()",
        )
        .bind(new_id())
        .bind(&actor.company_code)
        .bind(&cur)
        .bind(r.rate_date)
        .bind(&r.rate_to_krw)
        .bind(&by_trunc)
        .execute(&mut *tx)
        .await?;
        applied += 1;
    }
    let note = format!("source={source_tag} applied={applied} skippedKrw={skipped_krw}");
    audit(&mut *tx, actor, audit_action, "ExchangeRate", new_id(), Some(&note)).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({ "source": source_tag, "applied": applied, "skippedKrw": skipped_krw }),
    )
}

/// CSV 업로드 파싱 결과(일괄 환율 배열)를 검증·저장한다 (crm:admin 전용).
pub async fn import_rates(
    State(a): State<App>,
    actor: Actor,
    Body(input): Body<BulkRateInput>,
) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    upsert_batch(&a, &actor, &input.rows, "CSV", "EXCHANGE_RATE_IMPORTED").await
}

/// ERP 환율 테이블 인터페이스 동기화 (crm:admin 전용).
/// 요청 본문에 rates가 있으면 즉시 반영하고, 없으면 ERP_FX_URL 환경변수에서 Pull한다.
pub async fn sync_erp(
    State(a): State<App>,
    actor: Actor,
    Body(input): Body<Option<BulkRateInput>>,
) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    if let Some(payload) = input {
        return upsert_batch(&a, &actor, &payload.rows, "ERP_SYNC", "EXCHANGE_RATE_ERP_SYNCED").await;
    }
    let url = std::env::var("ERP_FX_URL").ok().filter(|v| !v.trim().is_empty()).ok_or_else(|| {
        problem(503, "ERP FX interface not configured")
            .detail("set ERP_FX_URL or pass ERP rates payload in request body")
    })?;
    let rows: Vec<BulkRateRow> = a
        .http
        .get(&url)
        .send()
        .await
        .map_err(|_| problem(502, "ERP FX request failed"))?
        .error_for_status()
        .map_err(|_| problem(502, "ERP FX upstream error"))?
        .json()
        .await
        .map_err(|_| problem(502, "Invalid ERP FX response"))?;
    upsert_batch(&a, &actor, &rows, "ERP_SYNC", "EXCHANGE_RATE_ERP_SYNCED").await
}

#[cfg(test)]
mod tests {
    use super::rate;

    #[test]
    fn rate_requires_positive_decimal_string() {
        assert!(rate("1350.5").is_ok());
        assert!(rate("0.000001").is_ok());
        assert!(rate("0").is_err());
        assert!(rate("0.000000").is_err());
        assert!(rate("-1").is_err());
        assert!(rate("1.1234567").is_err());
        assert!(rate("1e3").is_err());
        assert!(rate("").is_err());
    }
}
