// ERP·QMS·WMS·MDM CloudEvent 멱등 수신, Outbox HTTP·Shadow 릴레이, Event Archive 전달을 담당한다.
use std::{collections::HashMap, time::Duration};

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
fn opt_max<'a>(d: &'a Map<String, Value>, key: &str, max: usize) -> Option<&'a str> {
    d.get(key).and_then(Value::as_str).filter(|v| !v.is_empty() && v.len() <= max)
}
fn decimal_text<'a>(d: &'a Map<String, Value>, key: &str) -> ApiResult<&'a str> {
    let value = req(d, key)?;
    let (integer, fraction) = value.split_once('.').map_or((value, None), |(i, f)| (i, Some(f)));
    let digits = |part: &str, max: usize| !part.is_empty() && part.len() <= max && part.bytes().all(|b| b.is_ascii_digit());
    if digits(integer, 14) && fraction.is_none_or(|part| digits(part, 4)) && value.chars().any(|c| c != '0' && c != '.') {
        Ok(value)
    } else {
        Err(bad(key))
    }
}
fn validate_handoff_completion(status: &str, external_id: Option<&str>, reason: Option<&str>) -> ApiResult<()> {
    match status {
        "ACCEPTED" if external_id.is_none_or(|v| v.trim().is_empty()) => Err(bad("externalId")),
        "REJECTED" if reason.is_none_or(|v| v.trim().is_empty()) => Err(bad("reason")),
        _ => Ok(()),
    }
}
/// MDM 거래처 payload의 활성 CUSTOMER 역할. `roles`는 `{ role, currency, isActive }` 객체 배열이다.
fn partner_customer_role(d: &Map<String, Value>) -> Option<&Map<String, Value>> {
    d.get("roles")?.as_array()?.iter().filter_map(Value::as_object).find(|r| {
        r.get("role").and_then(Value::as_str) == Some("CUSTOMER") && r.get("isActive").and_then(Value::as_bool) != Some(false)
    })
}
fn partner_crm_role(d: &Map<String, Value>) -> Option<&Map<String, Value>> {
    partner_customer_role(d).or_else(|| {
        d.get("roles")?.as_array()?.iter().filter_map(Value::as_object).find(|r| {
            r.get("role").and_then(Value::as_str) == Some("PARTNER") && r.get("isActive").and_then(Value::as_bool) != Some(false)
        })
    })
}
fn partner_role_names(d: &Map<String, Value>) -> Value {
    let names: Vec<&str> = d.get("roles").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object)
        .filter(|r| r.get("isActive").and_then(Value::as_bool) != Some(false))
        .filter_map(|r| r.get("role").and_then(Value::as_str)).collect();
    json!(names)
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
        "com.ax.erp.customer.updated.v1" => {
            let customer = uuid(d, "erpCustomerId")?;
            // 더 오래된 sourceVersion 이벤트는 Projection을 덮어쓰지 않는다.
            let current: Option<Option<i32>> = sqlx::query_scalar("select source_version from crm.account_projections where company_code=$1 and erp_customer_id=$2 for update")
                .bind(c.company).bind(customer).fetch_optional(&mut **tx).await?;
            if is_stale(current.flatten(), c.version) {
                return Ok(());
            }
            // ERP payload에 roles가 없으면 MDM이 채운 역할을 보존한다.
            // SQL 조건은 첫 insert 동시 경합(잠글 행 없음)에 대비한 2차 방어다.
            sqlx::query("insert into crm.account_projections(id,company_code,erp_customer_id,customer_code,customer_name,status,country_code,currency,roles,source_version,last_event_at) values($1,$2,$3,$4,$5,$6,$7,$8,coalesce($9::jsonb,'[]'::jsonb),$10,$11) on conflict (company_code,erp_customer_id) do update set customer_code=excluded.customer_code,customer_name=excluded.customer_name,status=excluded.status,country_code=excluded.country_code,currency=excluded.currency,roles=coalesce($9::jsonb,crm.account_projections.roles),source_version=excluded.source_version,last_event_at=excluded.last_event_at where crm.account_projections.source_version is null or excluded.source_version is null or excluded.source_version >= crm.account_projections.source_version")
                .bind(new_id()).bind(c.company).bind(customer).bind(opt(d, "customerCode")).bind(opt(d, "customerName")).bind(opt(d, "status")).bind(opt(d, "countryCode")).bind(opt(d, "currency")).bind(d.get("roles").cloned()).bind(c.version).bind(c.time)
                .execute(&mut **tx).await?;
        }
        "com.ax.mdm.partner.created.v1" | "com.ax.mdm.partner.updated.v1" => {
            // ADR-CRM-001 (3단계): MDM 거래처 ID가 전사 통합 ID다. 활성 CUSTOMER·PARTNER 역할을 모두 반영한다.
            let Some(active_role) = partner_crm_role(d) else { return Ok(()) };
            let customer = uuid(d, "id")?;
            // MDM 버전은 ERP 버전과 체계가 달라 mdm_source_version으로 따로 역순을 막는다.
            let current: Option<Option<i32>> = sqlx::query_scalar("select mdm_source_version from crm.account_projections where company_code=$1 and erp_customer_id=$2 for update")
                .bind(c.company).bind(customer).fetch_optional(&mut **tx).await?;
            if is_stale(current.flatten(), c.version) {
                return Ok(());
            }
            let currency = active_role.get("currency").and_then(Value::as_str);
            // 식별·기본 속성만 갱신한다. status·source_version은 ERP 소유라 최초 insert 외에는 건드리지 않는다.
            sqlx::query("insert into crm.account_projections(id,company_code,erp_customer_id,customer_code,customer_name,status,country_code,currency,roles,mdm_source_version,last_event_at) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) on conflict (company_code,erp_customer_id) do update set customer_code=excluded.customer_code,customer_name=excluded.customer_name,country_code=excluded.country_code,currency=coalesce(excluded.currency,crm.account_projections.currency),roles=excluded.roles,mdm_source_version=excluded.mdm_source_version,last_event_at=greatest(excluded.last_event_at,crm.account_projections.last_event_at) where crm.account_projections.mdm_source_version is null or excluded.mdm_source_version is null or excluded.mdm_source_version >= crm.account_projections.mdm_source_version")
                .bind(new_id()).bind(c.company).bind(customer).bind(opt(d, "partnerCode")).bind(opt(d, "partnerName")).bind(opt(d, "status")).bind(opt(d, "countryCode")).bind(currency).bind(partner_role_names(d)).bind(c.version).bind(c.time)
                .execute(&mut **tx).await?;
        }
        "com.ax.erp.sales-order.confirmed.v1" | "com.ax.erp.sales-order.cancelled.v1" => {
            let customer = uuid(d, "customerId")?;
            let order = req(d, "id")?;
            reference(tx, c, "ERP", "SalesOrder", order, customer).await?;
            for line in line_ids(d) { reference(tx, c, "ERP", "SalesOrderLine", &line, customer).await?; }
            let label = if c.ev.kind.ends_with("confirmed.v1") { "수주 확정" } else { "수주 취소" };
            timeline(tx, c, customer, "ERP", order, &format!("{label}: {}", opt(d, "orderNo").unwrap_or(order))).await?;
            if c.ev.kind.ends_with("confirmed.v1") {
                if let Some(forecast_id) = opt(d, "forecastId") {
                    let forecast: Uuid = forecast_id.parse().map_err(|_| problem(400, "Invalid event payload").detail("forecastId must be UUID"))?;
                    let quantity = decimal_text(d, "actualQuantity")?;
                    let changed = sqlx::query("update crm.sales_forecasts set actual_quantity=$2::numeric,actual_order_id=$3,actual_updated_at=$4 where id=$1 and company_code=$5")
                        .bind(forecast).bind(quantity).bind(order).bind(c.time).bind(c.company)
                        .execute(&mut **tx).await?;
                    if changed.rows_affected() != 1 { return Err(problem(404, "Sales forecast not found")); }
                }
            }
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
            if let Some(forecast_id) = opt(d, "forecastId") {
                let forecast: Uuid = forecast_id.parse().map_err(|_| problem(400, "Invalid event payload").detail("forecastId must be UUID"))?;
                let quantity = decimal_text(d, "actualQuantity")?;
                let changed = sqlx::query("update crm.sales_forecasts set shipped_quantity=$2::numeric,shipment_id=$3,shipped_updated_at=$4 where id=$1 and company_code=$5")
                    .bind(forecast).bind(quantity).bind(issue).bind(c.time).bind(c.company)
                    .execute(&mut **tx).await?;
                if changed.rows_affected() != 1 { return Err(problem(404, "Sales forecast not found")); }
            }
        }
        "com.ax.erp.crm-handoff.completed.v1" => {
            let correlation = uuid(d, "correlationId")?;
            let status = req(d, "status")?;
            if !["ACCEPTED", "REJECTED"].contains(&status) { return Err(problem(400, "Invalid Handoff status")); }
            let external_id = opt(d, "externalId");
            let reason = opt_max(d, "reason", 2000);
            validate_handoff_completion(status, external_id, reason)?;
            let row = sqlx::query("select id, opportunity_id, quote_id from crm.external_handoffs where correlation_id=$1 and company_code=$2")
                .bind(correlation).bind(c.company).fetch_optional(&mut **tx).await?.ok_or_else(|| problem(404, "Handoff correlation not found"))?;
            let (id, opportunity): (Uuid, Uuid) = (row.get(0), row.get(1));
            let quote: Option<Uuid> = row.get(2);
            let done = sqlx::query("update crm.external_handoffs set status=$2::crm.\"HandoffStatus\",external_id=$3,last_error=$4,rejection_code=$5,rejection_reason=$6,completed_at=now(),attempt_count=attempt_count+1 where id=$1 and status='PENDING'")
                .bind(id).bind(status).bind(external_id).bind(reason).bind(opt(d, "reasonCode")).bind(reason).execute(&mut **tx).await?;
            if done.rows_affected() != 1 { return Err(problem(409, "Handoff already completed")); }
            sqlx::query("update crm.opportunities set handoff_status=$2::crm.\"HandoffStatus\",erp_reference_id=$3,version=version+1,updated_at=now() where id=$1")
                .bind(opportunity).bind(status).bind(opt(d, "externalId")).execute(&mut **tx).await?;
            if let Some(quote) = quote {
                sqlx::query("update crm.partner_quotes set order_status=$2,erp_order_id=$3,order_rejection_code=$4,order_rejection_reason=$5,order_updated_at=now(),version=version+1,updated_at=now() where id=$1 and order_status='PENDING'")
                    .bind(quote).bind(status).bind(external_id).bind(opt(d, "reasonCode")).bind(reason).execute(&mut **tx).await?;
            }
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
        "com.ax.mdm.item.created.v1" | "com.ax.mdm.item.updated.v1" | "com.ax.mdm.item.deactivated.v1" => {
            let item = uuid(d, "id")?;
            let code = req(d, "itemCode")?;
            // deactivated는 id·itemCode·status만 오므로 나머지 컬럼은 기존 값을 유지한다.
            let status = opt(d, "status").or(c.ev.kind.ends_with("deactivated.v1").then_some("INACTIVE"));
            // MDM 품목 이벤트에는 version이 없으므로 이벤트 시각이 더 오래되면 덮어쓰지 않는다.
            sqlx::query("insert into crm.item_projections(id,company_code,item_id,item_code,item_name,item_type,base_uom,spec,status,last_event_at) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) on conflict (company_code,item_id) do update set item_code=excluded.item_code,item_name=coalesce(excluded.item_name,crm.item_projections.item_name),item_type=coalesce(excluded.item_type,crm.item_projections.item_type),base_uom=coalesce(excluded.base_uom,crm.item_projections.base_uom),spec=coalesce(excluded.spec,crm.item_projections.spec),status=coalesce(excluded.status,crm.item_projections.status),last_event_at=excluded.last_event_at where excluded.last_event_at >= crm.item_projections.last_event_at")
                .bind(new_id()).bind(c.company).bind(item).bind(code).bind(opt(d, "itemName")).bind(opt(d, "itemType")).bind(opt(d, "baseUom"))
                .bind(d.get("spec").and_then(Value::as_str).map(|v| v.chars().take(500).collect::<String>())).bind(status).bind(c.time)
                .execute(&mut **tx).await?;
        }
        "com.ax.scm.demand-forecast.published.v1" => {
            let forecast = uuid(d, "forecastId")?;
            let external = req(d, "scmForecastId")?;
            let status = opt(d, "status").unwrap_or("PUBLISHED");
            if !["PUBLISHED", "REJECTED"].contains(&status) {
                return Err(problem(400, "Invalid SCM forecast status"));
            }
            let changed = sqlx::query("update crm.sales_forecasts set scm_status=$2,scm_forecast_id=$3,scm_reason=$4,scm_updated_at=$5 where id=$1 and company_code=$6")
                .bind(forecast).bind(status).bind(external).bind(opt_max(d, "reason", 2000)).bind(c.time).bind(c.company)
                .execute(&mut **tx).await?;
            if changed.rows_affected() != 1 { return Err(problem(404, "Sales forecast not found")); }
        }
        "com.ax.scm.sop.approved.v1" => {
            let forecast = uuid(d, "forecastId")?;
            let sop = req(d, "sopReferenceId")?;
            let status = opt(d, "status").unwrap_or("APPROVED");
            if !["APPROVED", "REJECTED"].contains(&status) {
                return Err(problem(400, "Invalid S&OP status"));
            }
            let changed = sqlx::query("update crm.sales_forecasts set sop_status=$2,sop_reference_id=$3,scm_reason=coalesce($4,scm_reason),scm_updated_at=$5 where id=$1 and company_code=$6")
                .bind(forecast).bind(status).bind(sop).bind(opt_max(d, "reason", 2000)).bind(c.time).bind(c.company)
                .execute(&mut **tx).await?;
            if changed.rows_affected() != 1 { return Err(problem(404, "Sales forecast not found")); }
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

// ---------- Outbox HTTP 릴레이 (R-3, EVENT_RELAY_MAP) ----------

/// 이벤트 유형별 전달 URL 목록. 값은 URL 문자열, URL 배열, `{target,url}` 배열(ADR-025 MDM 형식)을 모두 받는다.
pub type RelayMap = HashMap<String, Vec<String>>;

pub fn parse_relay_map(raw: &str) -> Result<RelayMap, String> {
    let parsed: Map<String, Value> = serde_json::from_str(raw).map_err(|e| format!("EVENT_RELAY_MAP must be a JSON object: {e}"))?;
    let url = |v: &Value| v.as_str().or_else(|| v.get("url").and_then(Value::as_str)).map(str::trim).filter(|u| u.starts_with("http://") || u.starts_with("https://")).map(str::to_owned);
    let mut map = RelayMap::new();
    for (kind, value) in parsed {
        let mut urls: Vec<String> = match &value {
            Value::Array(items) => items.iter().filter_map(url).collect(),
            other => url(other).into_iter().collect(),
        };
        urls.dedup();
        if urls.is_empty() { return Err(format!("EVENT_RELAY_MAP[{kind}] has no valid http(s) URL")); }
        map.insert(kind.trim().to_owned(), urls);
    }
    Ok(map)
}

/// 전달 결과 분류. 5xx·네트워크 오류만 재시도하고 4xx는 운영 조치 대상으로 격리한다(R-3 공통 전달 계약).
#[derive(Debug, PartialEq)]
enum Delivery {
    Delivered,
    Retry(String),
    DeadLetter(String),
}

fn classify(status: u16) -> Delivery {
    match status {
        200..=299 => Delivery::Delivered,
        400..=499 => Delivery::DeadLetter(format!("HTTP {status}")),
        _ => Delivery::Retry(format!("HTTP {status}")),
    }
}

/// 한 이벤트를 모든 대상에 보낸다. 수신측은 CloudEvent id로 멱등 처리하므로 재시도 시 이미 성공한 대상에 다시 보내도 안전하다.
async fn deliver(http: &reqwest::Client, secret: &str, urls: &[String], id: Uuid, payload: &Value) -> Delivery {
    for url in urls {
        let sent = http.post(url).header("X-Internal-Event-Secret", secret).header("X-Trace-Id", id.to_string()).header("X-AX-Relay", "crm-outbox")
            .json(payload).timeout(Duration::from_secs(5)).send().await;
        let result = match sent {
            Ok(r) => classify(r.status().as_u16()),
            Err(e) => Delivery::Retry(e.to_string()),
        };
        match result {
            Delivery::Delivered => {}
            Delivery::Retry(e) => return Delivery::Retry(format!("{url}: {e}")),
            Delivery::DeadLetter(e) => return Delivery::DeadLetter(format!("{url}: {e}")),
        }
    }
    Delivery::Delivered
}

/// 매핑된 유형의 미발행 Outbox 이벤트를 주기적으로 HTTP 전달한다. 매핑이 없거나 시크릿이 없으면 시작하지 않는다.
/// 매핑되지 않은 유형(예: customer-claim.received.v1)은 손대지 않는다.
// ponytail: 단일 인스턴스 가정(행 잠금 없음), 다중 기동 시 `for update skip locked` 임대 방식으로 바꾼다
pub fn spawn_event_relay(a: App) {
    if a.cfg.event_relay_map.is_empty() {
        tracing::warn!("EVENT_RELAY_MAP 미설정: Outbox HTTP 릴레이를 비활성화한다");
        return;
    }
    let Some(secret) = a.cfg.internal_event_secret.clone() else {
        tracing::error!("INTERNAL_EVENT_SECRET 미설정: 수신측 인증이 불가하므로 Outbox HTTP 릴레이를 시작하지 않는다");
        return;
    };
    let kinds: Vec<String> = a.cfg.event_relay_map.keys().cloned().collect();
    let interval = Duration::from_millis(a.cfg.relay_interval_ms);
    tracing::info!(?kinds, "Outbox HTTP 릴레이 시작");
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(interval).await;
            let rows = match sqlx::query("select id, type, payload from crm.outbox where published_at is null and dead_lettered_at is null and type = any($1) order by created_at asc limit 100")
                .bind(&kinds).fetch_all(&a.pool).await {
                Ok(rows) => rows,
                Err(e) => { tracing::error!(error = %e, "relay batch query failed"); continue; }
            };
            for row in rows {
                let (id, kind, payload): (Uuid, String, Value) = (row.get(0), row.get(1), row.get(2));
                let Some(urls) = a.cfg.event_relay_map.get(&kind) else { continue };
                let (sql, error) = match deliver(&a.http, &secret, urls, id, &payload).await {
                    Delivery::Delivered => ("update crm.outbox set published_at=now(),attempts=attempts+1,last_error=null where id=$1 and published_at is null", None),
                    Delivery::Retry(e) => ("update crm.outbox set attempts=attempts+1,last_error=$2 where id=$1", Some(e)),
                    Delivery::DeadLetter(e) => ("update crm.outbox set attempts=attempts+1,last_error=$2,dead_lettered_at=now() where id=$1", Some(e)),
                };
                if let Some(e) = &error { tracing::error!(%id, %kind, error = %e, "outbox relay failed"); }
                let error: Option<String> = error.map(|e| e.chars().take(1000).collect());
                if let Err(e) = sqlx::query(sql).bind(id).bind(error).execute(&a.pool).await {
                    tracing::error!(%id, error = %e, "outbox relay mark failed");
                }
            }
        }
    });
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
    fn partner_projection_uses_only_active_customer_role() {
        let d = json!({"roles": [{"role": "VENDOR", "isActive": true}, {"role": "CUSTOMER", "currency": "USD", "isActive": true}]});
        let d = d.as_object().unwrap();
        assert_eq!(partner_customer_role(d).and_then(|r| r.get("currency")).and_then(Value::as_str), Some("USD"));
        assert_eq!(partner_role_names(d), json!(["VENDOR", "CUSTOMER"]));
        let vendor_only = json!({"roles": [{"role": "VENDOR", "isActive": true}, {"role": "CUSTOMER", "isActive": false}]});
        assert!(partner_customer_role(vendor_only.as_object().unwrap()).is_none());
    }

    #[test]
    fn older_version_does_not_overwrite_newer() {
        assert!(is_stale(Some(5), Some(4)));
        assert!(!is_stale(Some(5), Some(5)));
        assert!(!is_stale(Some(5), Some(6)));
        // 버전이 없는 쪽은 비교할 수 없으므로 적용한다 (기존 SQL 규약과 동일).
        assert!(!is_stale(None, Some(1)));
        assert!(!is_stale(Some(1), None));
    }

    #[test]
    fn relay_map_accepts_string_array_and_target_objects() {
        let map = parse_relay_map(r#"{
            "com.ax.crm.erp-handoff.requested.v1": "http://127.0.0.1:4020/api/v1/internal/events/crm-erp-handoff-requested",
            "com.ax.crm.customer-claim.referred.v1": ["http://127.0.0.1:4070/a", "http://127.0.0.1:4070/a", "https://b"],
            "x": [{"target":"qms","url":"http://q"}]
        }"#).unwrap();
        assert_eq!(map["com.ax.crm.erp-handoff.requested.v1"], vec!["http://127.0.0.1:4020/api/v1/internal/events/crm-erp-handoff-requested"]);
        assert_eq!(map["com.ax.crm.customer-claim.referred.v1"], vec!["http://127.0.0.1:4070/a", "https://b"]);
        assert_eq!(map["x"], vec!["http://q"]);
    }

    #[test]
    fn relay_map_rejects_invalid_input() {
        assert!(parse_relay_map("[]").is_err());
        assert!(parse_relay_map("not json").is_err());
        assert!(parse_relay_map(r#"{"a":"ftp://x"}"#).is_err());
        assert!(parse_relay_map(r#"{"a":[]}"#).is_err());
    }

    #[test]
    fn handoff_completion_requires_result_details() {
        assert!(validate_handoff_completion("ACCEPTED", Some("SO-1"), None).is_ok());
        assert!(validate_handoff_completion("ACCEPTED", None, None).is_err());
        assert!(validate_handoff_completion("ACCEPTED", Some("  "), None).is_err());
        assert!(validate_handoff_completion("REJECTED", None, Some("credit blocked")).is_ok());
        assert!(validate_handoff_completion("REJECTED", None, None).is_err());
        assert!(validate_handoff_completion("REJECTED", None, Some("  ")).is_err());
        let mut payload = Map::new();
        payload.insert("reason".into(), Value::String("x".repeat(200)));
        assert_eq!(opt_max(&payload, "reason", 2000).map(str::len), Some(200));
    }

    #[test]
    fn actual_quantity_requires_positive_decimal_text() {
        let valid = json!({"actualQuantity": "12.5000"});
        assert_eq!(decimal_text(valid.as_object().unwrap(), "actualQuantity").unwrap(), "12.5000");
        for value in ["0", "0.0000", "12.12345", "12x"] {
            let payload = json!({"actualQuantity": value});
            assert!(decimal_text(payload.as_object().unwrap(), "actualQuantity").is_err());
        }
    }

    /// 모의 수신자: 경로 끝 숫자를 상태 코드로 돌려주고, 시크릿 헤더가 다르면 401을 준다.
    async fn mock_receiver() -> String {
        use axum::{extract::Path, http::HeaderMap, routing::post, Router};
        let app = Router::new().route("/:code", post(|Path(code): Path<u16>, h: HeaderMap| async move {
            if h.get("x-internal-event-secret").and_then(|v| v.to_str().ok()) != Some("s3cret") { return StatusCode::UNAUTHORIZED; }
            StatusCode::from_u16(code).unwrap()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    #[tokio::test]
    async fn deliver_sends_secret_and_classifies_each_target() {
        let base = mock_receiver().await;
        let http = reqwest::Client::new();
        let (id, body) = (Uuid::now_v7(), json!({"specversion":"1.0"}));
        let urls = |codes: &[u16]| codes.iter().map(|c| format!("{base}/{c}")).collect::<Vec<_>>();
        assert_eq!(deliver(&http, "s3cret", &urls(&[202, 200]), id, &body).await, Delivery::Delivered);
        assert!(matches!(deliver(&http, "s3cret", &urls(&[202, 503]), id, &body).await, Delivery::Retry(e) if e.ends_with("HTTP 503")));
        assert!(matches!(deliver(&http, "s3cret", &urls(&[422]), id, &body).await, Delivery::DeadLetter(_)));
        assert!(matches!(deliver(&http, "wrong", &urls(&[202]), id, &body).await, Delivery::DeadLetter(e) if e.ends_with("HTTP 401")));
        // 수신자 미기동(연결 거부)은 재시도 대상이다.
        assert!(matches!(deliver(&http, "s3cret", &["http://127.0.0.1:9/x".to_owned()], id, &body).await, Delivery::Retry(_)));
    }

    #[test]
    fn only_5xx_is_retried_and_4xx_is_dead_lettered() {
        assert_eq!(classify(202), Delivery::Delivered);
        assert_eq!(classify(200), Delivery::Delivered);
        assert_eq!(classify(503), Delivery::Retry("HTTP 503".into()));
        assert_eq!(classify(409), Delivery::DeadLetter("HTTP 409".into()));
    }
}
