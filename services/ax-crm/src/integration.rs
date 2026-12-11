// ERP·QMS·WMS CloudEvent 멱등 수신, Outbox Shadow 릴레이, Event Archive 전달을 담당한다.
use std::time::Duration;

use axum::{extract::State, http::StatusCode, response::Response};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::new_id,
    problem::{problem, ApiResult, Body, Problem},
    sales::out,
    App,
};

const ADMIN: &[&str] = &["crm:admin"];

#[derive(Deserialize)]
pub struct CloudEvent {
    specversion: String,
    id: String,
    source: String,
    #[serde(rename = "type")]
    kind: String,
    time: String,
    datacontenttype: String,
    data: Map<String, Value>,
}

fn bad(key: &str) -> Problem {
    problem(400, "Invalid event payload").detail(format!("{key} is required"))
}
fn req<'a>(d: &'a Map<String, Value>, key: &str) -> ApiResult<&'a str> {
    d.get(key).and_then(Value::as_str).filter(|v| !v.is_empty() && v.len() <= 100).ok_or_else(|| bad(key))
}
fn opt<'a>(d: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    d.get(key).and_then(Value::as_str).filter(|v| !v.is_empty() && v.len() <= 100)
}
fn uuid(d: &Map<String, Value>, key: &str) -> ApiResult<Uuid> {
    req(d, key)?.parse().map_err(|_| problem(400, "Invalid event payload").detail(format!("{key} must be UUID")))
}
fn line_ids(d: &Map<String, Value>) -> Vec<String> {
    d.get("lines").and_then(Value::as_array).map(|lines| {
        lines.iter().take(1000).filter_map(|l| l.get("lineId").and_then(Value::as_str).filter(|v| !v.is_empty() && v.len() <= 100).map(str::to_owned)).collect()
    }).unwrap_or_default()
}

struct Ctx<'a> {
    ev: &'a CloudEvent,
    company: &'a str,
    version: Option<i32>,
    time: DateTime<Utc>,
}

async fn reference(tx: &mut Transaction<'_, Postgres>, c: &Ctx<'_>, system: &str, kind: &str, id: &str, customer: Uuid) -> ApiResult<()> {
    sqlx::query("insert into crm.external_reference_projections(id,company_code,source_system,reference_type,reference_id,erp_customer_id,source_version,last_event_at) values($1,$2,$3::crm.\"SourceSystem\",$4,$5,$6,$7,$8) on conflict (company_code,source_system,reference_type,reference_id) do update set erp_customer_id=excluded.erp_customer_id,source_version=excluded.source_version,last_event_at=excluded.last_event_at")
        .bind(new_id()).bind(c.company).bind(system).bind(kind).bind(id).bind(customer).bind(c.version).bind(c.time)
        .execute(&mut **tx).await?;
    Ok(())
}

async fn correlated(tx: &mut Transaction<'_, Postgres>, company: &str, kind: &str, id: &str) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("select erp_customer_id from crm.external_reference_projections where company_code=$1 and source_system='ERP' and reference_type=$2 and reference_id=$3")
        .bind(company).bind(kind).bind(id).fetch_optional(&mut **tx).await?)
}

async fn timeline(tx: &mut Transaction<'_, Postgres>, c: &Ctx<'_>, customer: Uuid, system: &str, source_id: &str, summary: &str) -> ApiResult<()> {
    let tail = c.version.map(|v| v.to_string()).unwrap_or_else(|| c.ev.id.clone());
    let key = format!("{}:{}:{}:{}:{}", c.company, c.ev.source, c.ev.kind, source_id, tail);
    sqlx::query("insert into crm.timeline_entries(id,dedup_key,company_code,erp_customer_id,source_system,source_type,source_id,source_version,occurred_at,summary) values($1,$2,$3,$4,$5::crm.\"SourceSystem\",$6,$7,$8,$9,$10) on conflict (dedup_key) do nothing")
        .bind(new_id()).bind(key).bind(c.company).bind(customer).bind(system).bind(&c.ev.kind).bind(source_id).bind(c.version).bind(c.time).bind(summary)
        .execute(&mut **tx).await?;
    Ok(())
}

/// 수신 버전이 저장 버전보다 낮으면 오래된 이벤트다. 어느 한쪽이라도 버전이 없으면 비교하지 않는다.
fn is_stale(current: Option<i32>, incoming: Option<i32>) -> bool {
    matches!((current, incoming), (Some(cur), Some(new)) if new < cur)
}

async fn apply(tx: &mut Transaction<'_, Postgres>, c: &Ctx<'_>, d: &Map<String, Value>) -> ApiResult<()> {
    match c.ev.kind.as_str() {
        "com.ax.erp.customer.updated.v1" | "com.ax.mdm.partner.created.v1" | "com.ax.mdm.partner.updated.v1" => {
            let customer = uuid(d, "erpCustomerId")?;
            // 더 오래된 sourceVersion 이벤트는 Projection을 덮어쓰지 않는다.
            let current: Option<Option<i32>> = sqlx::query_scalar("select source_version from crm.account_projections where company_code=$1 and erp_customer_id=$2 for update")
                .bind(c.company).bind(customer).fetch_optional(&mut **tx).await?;
            if is_stale(current.flatten(), c.version) {
                return Ok(());
            }
            // SQL 조건은 첫 insert 동시 경합(잠글 행 없음)에 대비한 2차 방어다.
            let roles = d.get("roles").cloned().unwrap_or_else(|| json!([]));
            sqlx::query("insert into crm.account_projections(id,company_code,erp_customer_id,customer_code,customer_name,status,country_code,currency,roles,source_version,last_event_at) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) on conflict (company_code,erp_customer_id) do update set customer_code=excluded.customer_code,customer_name=excluded.customer_name,status=excluded.status,country_code=excluded.country_code,currency=excluded.currency,roles=excluded.roles,source_version=excluded.source_version,last_event_at=excluded.last_event_at where crm.account_projections.source_version is null or excluded.source_version is null or excluded.source_version >= crm.account_projections.source_version")
                .bind(new_id()).bind(c.company).bind(customer).bind(opt(d, "customerCode")).bind(opt(d, "customerName")).bind(opt(d, "status")).bind(opt(d, "countryCode")).bind(opt(d, "currency")).bind(roles).bind(c.version).bind(c.time)
                .execute(&mut **tx).await?;
        }
        "com.ax.erp.sales-order.confirmed.v1" | "com.ax.erp.sales-order.cancelled.v1" => {
            let customer = uuid(d, "customerId")?;
            let order = req(d, "id")?;
            reference(tx, c, "ERP", "SalesOrder", order, customer).await?;
            for line in line_ids(d) { reference(tx, c, "ERP", "SalesOrderLine", &line, customer).await?; }
            let label = if c.ev.kind.ends_with("confirmed.v1") { "수주 확정" } else { "수주 취소" };
            timeline(tx, c, customer, "ERP", order, &format!("{label}: {}", opt(d, "orderNo").unwrap_or(order))).await?;
        }
        "com.ax.erp.shipment-instruction.issued.v1" => {
            let customer = correlated(tx, c.company, "SalesOrder", req(d, "salesOrderId")?).await?.ok_or_else(|| problem(409, "Sales Order correlation missing"))?;
            reference(tx, c, "ERP", "ShipmentInstruction", req(d, "shipmentInstructionId")?, customer).await?;
            for line in line_ids(d) { reference(tx, c, "ERP", "ShipmentInstructionLine", &line, customer).await?; }
        }
        "com.ax.erp.invoice.issued.v1" => {
            let customer = uuid(d, "customerId")?;
            let invoice = req(d, "id")?;
            timeline(tx, c, customer, "ERP", invoice, &format!("Invoice 발행: {}", opt(d, "invoiceNo").unwrap_or(invoice))).await?;
        }
        "com.ax.wms.goods-issue.recorded.v1" => {
            let customer = correlated(tx, c.company, "ShipmentInstructionLine", req(d, "refId")?).await?.ok_or_else(|| problem(409, "Shipment Instruction correlation missing"))?;
            let issue = req(d, "id")?;
            timeline(tx, c, customer, "WMS", issue, &format!("Goods Issue 기록: {issue}")).await?;
        }
        "com.ax.erp.crm-handoff.completed.v1" => {
            let correlation = uuid(d, "correlationId")?;
            let status = req(d, "status")?;
            if !["ACCEPTED", "REJECTED"].contains(&status) { return Err(problem(400, "Invalid Handoff status")); }
            let row = sqlx::query("select id, opportunity_id from crm.external_handoffs where correlation_id=$1 and company_code=$2")
                .bind(correlation).bind(c.company).fetch_optional(&mut **tx).await?.ok_or_else(|| problem(404, "Handoff correlation not found"))?;
            let (id, opportunity): (Uuid, Uuid) = (row.get(0), row.get(1));
            let done = sqlx::query("update crm.external_handoffs set status=$2::crm.\"HandoffStatus\",external_id=$3,last_error=$4,completed_at=now(),attempt_count=attempt_count+1 where id=$1 and status='PENDING'")
                .bind(id).bind(status).bind(opt(d, "externalId")).bind(opt(d, "reason")).execute(&mut **tx).await?;
            if done.rows_affected() != 1 { return Err(problem(409, "Handoff already completed")); }
            sqlx::query("update crm.opportunities set handoff_status=$2::crm.\"HandoffStatus\",erp_reference_id=$3,version=version+1,updated_at=now() where id=$1")
                .bind(opportunity).bind(status).bind(opt(d, "externalId")).execute(&mut **tx).await?;
        }
        "com.ax.qms.customer-claim.status-changed.v1" => {
            let correlation = uuid(d, "qmsCorrelationId")?;
            let row = sqlx::query("select id, erp_customer_id from crm.customer_claims where qms_correlation_id=$1 and company_code=$2")
                .bind(correlation).bind(c.company).fetch_optional(&mut **tx).await?.ok_or_else(|| problem(404, "Claim correlation not found"))?;
            let (id, customer): (Uuid, Uuid) = (row.get(0), row.get(1));
            let case = match opt(d, "qmsCaseId") {
                Some(v) => Some(v.parse::<Uuid>().map_err(|_| problem(400, "Invalid event payload").detail("qmsCaseId must be UUID"))?),
                None => None,
            };
            let moved = sqlx::query("update crm.customer_claims set qms_case_id=$2,status='RESPONSE_READY',customer_communication_status='READY',version=version+1,updated_at=now() where id=$1 and status='REFERRED_TO_QMS'")
                .bind(id).bind(case).execute(&mut **tx).await?;
            if moved.rows_affected() != 1 { return Err(problem(409, "Claim is not referred to QMS")); }
            timeline(tx, c, customer, "QMS", &case.unwrap_or(correlation).to_string(), "품질조사 고객 회신 준비").await?;
        }
        "com.ax.qms.capa.completed.v1" => {
            if let Some(claim) = opt(d, "claimId").and_then(|v| v.parse::<Uuid>().ok()) {
                let customer: Option<Uuid> = sqlx::query_scalar("select erp_customer_id from crm.customer_claims where id=$1 and company_code=$2")
                    .bind(claim).bind(c.company).fetch_optional(&mut **tx).await?;
                if let Some(customer) = customer { timeline(tx, c, customer, "QMS", req(d, "capaId")?, "CAPA 완료").await?; }
            }
        }
        other => return Err(problem(422, "Unsupported Event type").detail(other.to_owned())),
    }
    Ok(())
}

pub async fn consume(State(a): State<App>, actor: Actor, Body(ev): Body<CloudEvent>) -> ApiResult<Response> {
    actor.require(ADMIN)?;
    if ev.specversion != "1.0" || ev.datacontenttype != "application/json" {
        return Err(problem(400, "CloudEvents 1.0 JSON required"));
    }
    let time = DateTime::parse_from_rfc3339(&ev.time).map(|t| t.with_timezone(&Utc));
    let event_id: Result<Uuid, _> = ev.id.parse();
    let (Ok(time), Ok(event_id)) = (time, event_id) else { return Err(problem(400, "Invalid CloudEvent envelope")) };
    if ev.source.is_empty() || ev.source.len() > 100 || ev.kind.is_empty() || ev.kind.len() > 200 {
        return Err(problem(400, "Invalid CloudEvent envelope"));
    }
    let hash = hex::encode(Sha256::digest(serde_json::to_vec(&ev.data).unwrap_or_default()));
    let existing: Option<String> = sqlx::query_scalar("select payload_hash from crm.processed_events where event_id=$1").bind(event_id).fetch_optional(&a.pool).await?;
    if let Some(prior) = existing {
        if prior != hash { return Err(problem(409, "Event ID payload conflict")); }
        return out(StatusCode::OK, json!({ "duplicate": true, "eventId": ev.id }));
    }
    let company = req(&ev.data, "companyCode")?.to_owned();
    // 회사 경계: 자기 회사 이벤트만 수신한다. 플랫폼 관리자만 다른 회사 이벤트를 중계할 수 있다.
    if company != actor.company_code && !actor.roles.iter().any(|r| r == "platform:admin") {
        return Err(problem(403, "Forbidden").detail("event companyCode must match caller company"));
    }
    let version = ev.data.get("version").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok());
    let ctx = Ctx { ev: &ev, company: &company, version, time };
    let mut tx = a.pool.begin().await?;
    apply(&mut tx, &ctx, &ev.data).await?;
    let key = opt(&ev.data, "id").or_else(|| opt(&ev.data, "claimId")).unwrap_or(&ev.id);
    sqlx::query("insert into crm.processed_events(event_id,event_type,event_source,business_key,payload_hash,source_version) values($1,$2,$3,$4,$5,$6)")
        .bind(event_id).bind(&ev.kind).bind(&ev.source).bind(format!("{company}:{key}")).bind(&hash).bind(version)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "duplicate": false, "eventId": ev.id }))
}

pub async fn relay(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.require(ADMIN)?;
    let ids: Vec<Uuid> = sqlx::query_scalar("select id from crm.outbox where published_at is null order by created_at asc limit 100").fetch_all(&a.pool).await?;
    if a.cfg.outbox_transport != "shadow" {
        return out(StatusCode::OK, json!({ "mode": a.cfg.outbox_transport, "delivered": 0, "pending": ids.len() }));
    }
    sqlx::query("update crm.outbox set published_at=now(),attempts=attempts+1 where id = any($1) and published_at is null").bind(&ids).execute(&a.pool).await?;
    out(StatusCode::OK, json!({ "mode": "shadow", "delivered": ids.len(), "liveExternalDelivery": false, "eventIds": ids }))
}

// ---------- Event Archive 중계 (EDP-SPEC-028, 4050) ----------

#[derive(Clone)]
pub struct ArchiveCfg {
    pub url: String,
    pub token_url: String,
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Deserialize)]
struct TokenBody {
    access_token: String,
    expires_in: Option<u64>,
}

async fn token(a: &App, cfg: &ArchiveCfg, cache: &Mutex<Option<(String, std::time::Instant)>>) -> Result<String, String> {
    let mut slot = cache.lock().await;
    if let Some((value, until)) = slot.as_ref() {
        if *until > std::time::Instant::now() { return Ok(value.clone()); }
    }
    let form = [("grant_type", "client_credentials"), ("client_id", cfg.client_id.as_str()), ("client_secret", cfg.client_secret.as_str())];
    let res = a.http.post(&cfg.token_url).form(&form).timeout(Duration::from_secs(5)).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() { return Err(format!("token endpoint HTTP {}", res.status())); }
    let body: TokenBody = res.json().await.map_err(|e| e.to_string())?;
    let ttl = body.expires_in.unwrap_or(60).saturating_sub(30);
    *slot = Some((body.access_token.clone(), std::time::Instant::now() + Duration::from_secs(ttl)));
    Ok(body.access_token)
}

/// Outbox의 미보관 이벤트를 주기적으로 Event Archive에 전달한다. 설정이 없으면 시작하지 않는다.
pub fn spawn_archive_relay(a: App) {
    let Some(cfg) = a.cfg.archive.clone() else {
        tracing::warn!("ARCHIVE_URL 등 Event Archive 설정이 없어 Archive 전달을 비활성화한다");
        return;
    };
    let interval = Duration::from_millis(a.cfg.relay_interval_ms);
    tokio::spawn(async move {
        let cache = Mutex::new(None);
        loop {
            tokio::time::sleep(interval).await;
            let rows = match sqlx::query("select id, payload from crm.outbox where archived_at is null order by created_at asc limit 100").fetch_all(&a.pool).await {
                Ok(rows) => rows,
                Err(e) => { tracing::error!(error = %e, "archive batch query failed"); continue; }
            };
            for row in rows {
                let (id, payload): (Uuid, Value) = (row.get(0), row.get(1));
                let bearer = match token(&a, &cfg, &cache).await {
                    Ok(t) => t,
                    Err(e) => { tracing::error!(error = %e, "archive token failed"); break; }
                };
                let sent = a.http.post(&cfg.url).bearer_auth(bearer).header("X-Trace-Id", id.to_string()).header("X-AX-Relay", "crm-event-archive")
                    .json(&payload).timeout(Duration::from_secs(5)).send().await;
                match sent {
                    Ok(r) if r.status().is_success() => {
                        if let Err(e) = sqlx::query("update crm.outbox set archived_at=now() where id=$1 and archived_at is null").bind(id).execute(&a.pool).await {
                            tracing::error!(%id, error = %e, "archive mark failed");
                        }
                    }
                    Ok(r) => tracing::error!(%id, status = %r.status(), "archive delivery rejected"),
                    Err(e) => tracing::error!(%id, error = %e, "archive delivery failed"),
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_version_does_not_overwrite_newer() {
        assert!(is_stale(Some(5), Some(4)));
        assert!(!is_stale(Some(5), Some(5)));
        assert!(!is_stale(Some(5), Some(6)));
        // 버전이 없는 쪽은 비교할 수 없으므로 적용한다 (기존 SQL 규약과 동일).
        assert!(!is_stale(None, Some(1)));
        assert!(!is_stale(Some(1), None));
    }
}
