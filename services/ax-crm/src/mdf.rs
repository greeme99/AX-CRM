// 파트너 MDF(Market Development Fund) 신청·승인·집행 증적 워크플로우 API를 제공한다.
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, camel, currency, event, new_id, one_of, opt_text, text, version},
    fx,
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, out, page, s, status_filter, Q},
    App,
};

const SUBMITTERS: &[&str] = &[
    "crm:partner-sales",
    "crm:sales-representative",
    "crm:sales-manager",
    "crm:admin",
];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const CAMPAIGNS: &[&str] = &["EXHIBITION", "SEMINAR", "DIGITAL", "CO_MARKETING", "OTHER"];
const STATUSES: &[&str] = &["DRAFT", "SUBMITTED", "APPROVED", "REJECTED", "CLAIM_SUBMITTED", "CLOSED"];
const MDF_ROW: &str = "to_jsonb(t) || jsonb_build_object('requested_amount', t.requested_amount::text, 'fx_rate', t.fx_rate::text, 'requested_amount_krw', t.requested_amount_krw::text, 'actual_spend_amount', t.actual_spend_amount::text)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MdfInput {
    partner_erp_customer_id: Option<Uuid>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    title: String,
    campaign_type: String,
    currency: String,
    requested_amount: String,
    planned_start_date: NaiveDate,
    planned_end_date: NaiveDate,
    description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MdfReview {
    decision: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MdfClaim {
    evidence_note: String,
    actual_spend_amount: String,
}

pub async fn list_mdf(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, STATUSES)?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let (page_no, size) = page(&q);
    let filter = r#"t.company_code=$1
        and (
            $2::bool
            or t.requester_id=$3
        )
        and (
            $4::bool
            or t.requester_id=$3
            or (
                cardinality($5::text[]) > 0
                and (t.sales_org_code = any($5) or t.business_unit_code = any($6))
            )
        )
        and ($7::text is null or t.status=$7)"#;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.partner_mdf_requests t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {MDF_ROW} from crm.partner_mdf_requests t where {filter} order by t.created_at desc limit $8 offset $9"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn create_mdf(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<MdfInput>,
) -> ApiResult<Response> {
    actor.require(SUBMITTERS)?;
    text("title", &d.title, 1, 200)?;
    one_of("campaignType", &d.campaign_type, CAMPAIGNS)?;
    let cur = currency(&d.currency)?;
    amount(&Some(d.requested_amount.clone()))?;
    if !d.requested_amount.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        return Err(problem(400, "Invalid request").detail("requestedAmount must be positive"));
    }
    if d.planned_end_date < d.planned_start_date {
        return Err(problem(400, "Invalid request").detail("plannedEndDate must be on or after plannedStartDate"));
    }
    text("description", &d.description, 1, 4000)?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    if !actor.has_data_scope(d.sales_org_code.as_deref(), d.business_unit_code.as_deref()) {
        return Err(problem(403, "Forbidden").detail("data scope does not include requested org"));
    }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.partner_mdf_requests(id,company_code,requester_id,partner_erp_customer_id,sales_org_code,business_unit_code,title,campaign_type,currency,requested_amount,planned_start_date,planned_end_date,description) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::numeric,$11,$12,$13)")
        .bind(id)
        .bind(&actor.company_code)
        .bind(&actor.actor_id)
        .bind(d.partner_erp_customer_id)
        .bind(&d.sales_org_code)
        .bind(&d.business_unit_code)
        .bind(&d.title)
        .bind(&d.campaign_type)
        .bind(&cur)
        .bind(&d.requested_amount)
        .bind(d.planned_start_date)
        .bind(d.planned_end_date)
        .bind(&d.description)
        .execute(&mut *tx)
        .await?;
    fx::fix_mdf(&mut tx, id).await?;
    audit(&mut *tx, &actor, "MDF_CREATED", "PartnerMdfRequest", id, Some(&d.title)).await?;
    let row = find(&mut *tx, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn submit_mdf(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(SUBMITTERS)?;
    let v = version(&h)?;
    let current = find(&a.pool, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    if s(&current, "requester_id") != actor.actor_id && !actor.unrestricted_scope() {
        return Err(problem(404, "PartnerMdfRequest not found"));
    }
    let st = s(&current, "status");
    if st != "DRAFT" && st != "REJECTED" {
        return Err(problem(409, "Only DRAFT or REJECTED MDF can be submitted"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.partner_mdf_requests set status='SUBMITTED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "PartnerMdfRequest")?;
    audit(&mut *tx, &actor, "MDF_SUBMITTED", "PartnerMdfRequest", id, None).await?;
    event(
        &mut *tx,
        "com.ax.crm.partner.mdf.submitted.v1",
        json!({ "mdfId": id, "companyCode": actor.company_code, "requesterId": s(&current, "requester_id"), "submittedAt": Utc::now() }),
    )
    .await?;
    let row = find(&mut *tx, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn review_mdf(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<MdfReview>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    one_of("decision", &d.decision, &["APPROVE", "REJECT"])?;
    opt_text("note", &d.note, 1000)?;
    if d.decision == "REJECT" && d.note.as_deref().is_none_or(|n| n.trim().is_empty()) {
        return Err(problem(400, "Invalid request").detail("note is required when rejecting"));
    }
    let v = version(&h)?;
    let current = find(&a.pool, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    let so = current.get("sales_org_code").and_then(Value::as_str);
    let bu = current.get("business_unit_code").and_then(Value::as_str);
    if !actor.has_data_scope(so, bu) {
        return Err(problem(404, "PartnerMdfRequest not found"));
    }
    if s(&current, "status") != "SUBMITTED" {
        return Err(problem(409, "Only SUBMITTED MDF can be reviewed"));
    }
    let next = if d.decision == "APPROVE" { "APPROVED" } else { "REJECTED" };
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.partner_mdf_requests set status=$4,reviewer_id=$5,review_note=$6,reviewed_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(next).bind(&actor.actor_id).bind(&d.note)
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "PartnerMdfRequest")?;
    audit(&mut *tx, &actor, if next == "APPROVED" { "MDF_APPROVED" } else { "MDF_REJECTED" }, "PartnerMdfRequest", id, d.note.as_deref()).await?;
    event(
        &mut *tx,
        if next == "APPROVED" { "com.ax.crm.partner.mdf.approved.v1" } else { "com.ax.crm.partner.mdf.rejected.v1" },
        json!({ "mdfId": id, "companyCode": actor.company_code, "status": next, "reviewedAt": Utc::now() }),
    )
    .await?;
    let row = find(&mut *tx, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn claim_mdf(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<MdfClaim>,
) -> ApiResult<Response> {
    actor.require(SUBMITTERS)?;
    text("evidenceNote", &d.evidence_note, 1, 4000)?;
    amount(&Some(d.actual_spend_amount.clone()))?;
    let v = version(&h)?;
    let current = find(&a.pool, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    if s(&current, "requester_id") != actor.actor_id && !actor.unrestricted_scope() {
        return Err(problem(404, "PartnerMdfRequest not found"));
    }
    if s(&current, "status") != "APPROVED" {
        return Err(problem(409, "Only APPROVED MDF can submit claim evidence"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.partner_mdf_requests set status='CLAIM_SUBMITTED',evidence_note=$4,actual_spend_amount=$5::numeric,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.evidence_note).bind(&d.actual_spend_amount)
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "PartnerMdfRequest")?;
    audit(&mut *tx, &actor, "MDF_CLAIM_SUBMITTED", "PartnerMdfRequest", id, Some(&d.actual_spend_amount)).await?;
    event(
        &mut *tx,
        "com.ax.crm.partner.mdf.claim-submitted.v1",
        json!({ "mdfId": id, "companyCode": actor.company_code, "actualSpendAmount": d.actual_spend_amount, "submittedAt": Utc::now() }),
    )
    .await?;
    let row = find(&mut *tx, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn close_mdf(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let v = version(&h)?;
    let current = find(&a.pool, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    let so = current.get("sales_org_code").and_then(Value::as_str);
    let bu = current.get("business_unit_code").and_then(Value::as_str);
    if !actor.has_data_scope(so, bu) {
        return Err(problem(404, "PartnerMdfRequest not found"));
    }
    if s(&current, "status") != "CLAIM_SUBMITTED" {
        return Err(problem(409, "Only CLAIM_SUBMITTED MDF can be closed"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.partner_mdf_requests set status='CLOSED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v)
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "PartnerMdfRequest")?;
    audit(&mut *tx, &actor, "MDF_CLOSED", "PartnerMdfRequest", id, None).await?;
    let row = find(&mut *tx, MDF_ROW, "partner_mdf_requests", "PartnerMdfRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}
