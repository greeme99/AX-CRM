// 한국형 범용 품의/샘플/승인원(세일즈포인트 벤치마킹) 워크플로우 API를 제공한다.
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, camel, currency, new_id, one_of, opt_text, text, version},
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, out, page, s, status_filter, Q},
    App,
};

const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager", "crm:admin"];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const CATEGORIES: &[&str] = &["SAMPLE", "DISCOUNT", "SPECIAL_PRICE", "CONTRACT", "EXPENSE", "OTHER"];
const STATUSES: &[&str] = &["DRAFT", "PENDING", "APPROVED", "REJECTED"];
const ROW: &str = "to_jsonb(t) || jsonb_build_object('requested_amount', t.requested_amount::text)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalInput {
    category: String,
    title: String,
    body: String,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    related_entity_type: Option<String>,
    related_entity_id: Option<Uuid>,
    requested_amount: Option<String>,
    currency: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalReview {
    decision: String,
    comment: Option<String>,
}

pub async fn list_approvals(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, STATUSES)?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let (page_no, size) = page(&q);
    let filter = r#"t.company_code=$1
        and ($2::bool or t.requester_id=$3)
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
        "select count(*) from crm.approval_requests t where {filter}"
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
        "select {ROW} from crm.approval_requests t where {filter} order by t.created_at desc limit $8 offset $9"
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

pub async fn create_approval(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<ApprovalInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    one_of("category", &d.category, CATEGORIES)?;
    text("title", &d.title, 1, 200)?;
    text("body", &d.body, 1, 4000)?;
    amount(&d.requested_amount)?;
    let cur = currency(d.currency.as_deref().unwrap_or("KRW"))?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    opt_text("relatedEntityType", &d.related_entity_type, 40)?;
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.approval_requests(id,company_code,requester_id,sales_org_code,business_unit_code,category,title,body,related_entity_type,related_entity_id,requested_amount,currency) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::numeric,$12)")
        .bind(id)
        .bind(&actor.company_code)
        .bind(&actor.actor_id)
        .bind(&d.sales_org_code)
        .bind(&d.business_unit_code)
        .bind(&d.category)
        .bind(&d.title)
        .bind(&d.body)
        .bind(&d.related_entity_type)
        .bind(d.related_entity_id)
        .bind(&d.requested_amount)
        .bind(&cur)
        .execute(&mut *tx)
        .await?;
    audit(&mut *tx, &actor, "APPROVAL_CREATED", "ApprovalRequest", id, Some(&d.title)).await?;
    let row = find(&mut *tx, ROW, "approval_requests", "ApprovalRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn submit_approval(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let v = version(&h)?;
    let current = find(&a.pool, ROW, "approval_requests", "ApprovalRequest", id, &actor.company_code).await?;
    if s(&current, "requester_id") != actor.actor_id && !actor.unrestricted_scope() {
        return Err(problem(404, "ApprovalRequest not found"));
    }
    let st = s(&current, "status");
    if st != "DRAFT" && st != "REJECTED" {
        return Err(problem(409, "Only DRAFT or REJECTED approval can be submitted"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.approval_requests set status='PENDING',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "ApprovalRequest")?;
    audit(&mut *tx, &actor, "APPROVAL_SUBMITTED", "ApprovalRequest", id, None).await?;
    let row = find(&mut *tx, ROW, "approval_requests", "ApprovalRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn review_approval(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<ApprovalReview>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    one_of("decision", &d.decision, &["APPROVE", "REJECT"])?;
    opt_text("comment", &d.comment, 1000)?;
    if d.decision == "REJECT" && d.comment.as_deref().is_none_or(|c| c.trim().is_empty()) {
        return Err(problem(400, "Invalid request").detail("comment is required when rejecting"));
    }
    let v = version(&h)?;
    let current = find(&a.pool, ROW, "approval_requests", "ApprovalRequest", id, &actor.company_code).await?;
    if !actor.has_data_scope(
        current.get("sales_org_code").and_then(Value::as_str),
        current.get("business_unit_code").and_then(Value::as_str),
    ) {
        return Err(problem(404, "ApprovalRequest not found"));
    }
    if s(&current, "status") != "PENDING" {
        return Err(problem(409, "Only PENDING approval can be reviewed"));
    }
    let next = if d.decision == "APPROVE" { "APPROVED" } else { "REJECTED" };
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.approval_requests set status=$4,approver_id=$5,decision_comment=$6,decided_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(next).bind(&actor.actor_id).bind(&d.comment).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "ApprovalRequest")?;
    audit(&mut *tx, &actor, if next == "APPROVED" { "APPROVAL_APPROVED" } else { "APPROVAL_REJECTED" }, "ApprovalRequest", id, d.comment.as_deref()).await?;
    let row = find(&mut *tx, ROW, "approval_requests", "ApprovalRequest", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}
