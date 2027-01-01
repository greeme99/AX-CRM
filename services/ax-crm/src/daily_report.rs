// 한국형 영업일보(세일즈포인트 벤치마킹) 등록·수정·제출·검토 API를 제공한다.
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{audit, camel, new_id, opt_text, text, version, ROW},
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, out, page, s, status_filter, Q},
    App,
};

const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager", "crm:admin"];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const STATUSES: &[&str] = &["DRAFT", "SUBMITTED", "REVIEWED"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DailyReportInput {
    report_date: Option<NaiveDate>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    summary: Option<String>,
    next_plan: Option<String>,
    issues: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewInput {
    comment: Option<String>,
}

pub async fn list_reports(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, STATUSES)?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let owner_filter = q.get("ownerId").filter(|v| !v.is_empty()).cloned();
    let (page_no, size) = page(&q);
    let filter = r#"t.company_code=$1
        and ($2::bool or t.owner_id=$3)
        and (
            $4::bool
            or t.owner_id=$3
            or (
                cardinality($5::text[]) > 0
                and (t.sales_org_code = any($5) or t.business_unit_code = any($6))
            )
        )
        and ($7::text is null or t.status=$7)
        and ($8::text is null or t.owner_id=$8)"#;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.sales_daily_reports t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .bind(&owner_filter)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {ROW} from crm.sales_daily_reports t where {filter} order by t.report_date desc, t.updated_at desc limit $9 offset $10"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .bind(&owner_filter)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn create_report(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<DailyReportInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let report_date = d
        .report_date
        .ok_or_else(|| problem(400, "Invalid request").detail("reportDate is required"))?;
    let summary = d
        .summary
        .as_deref()
        .ok_or_else(|| problem(400, "Invalid request").detail("summary is required"))?;
    text("summary", summary, 1, 4000)?;
    opt_text("nextPlan", &d.next_plan, 2000)?;
    opt_text("issues", &d.issues, 2000)?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;

    let interaction_count: i64 = sqlx::query_scalar(
        "select count(*) from crm.interactions where company_code=$1 and created_by=$2 and occurred_at::date=$3",
    )
    .bind(&actor.company_code)
    .bind(&actor.actor_id)
    .bind(report_date)
    .fetch_one(&a.pool)
    .await?;

    let id = new_id();
    let mut tx = a.pool.begin().await?;
    let inserted = sqlx::query(
        "insert into crm.sales_daily_reports(id,company_code,owner_id,report_date,sales_org_code,business_unit_code,summary,next_plan,issues,interaction_count) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) on conflict (company_code,owner_id,report_date) do nothing",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(&actor.actor_id)
    .bind(report_date)
    .bind(&d.sales_org_code)
    .bind(&d.business_unit_code)
    .bind(summary)
    .bind(&d.next_plan)
    .bind(&d.issues)
    .bind(interaction_count as i32)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(problem(409, "Daily report already exists for this date"));
    }
    audit(&mut *tx, &actor, "DAILY_REPORT_CREATED", "SalesDailyReport", id, None).await?;
    let row = find(&mut *tx, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn update_report(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<DailyReportInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let v = version(&h)?;
    if let Some(summary) = &d.summary {
        text("summary", summary, 1, 4000)?;
    }
    opt_text("nextPlan", &d.next_plan, 2000)?;
    opt_text("issues", &d.issues, 2000)?;
    let current = find(&a.pool, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    if s(&current, "owner_id") != actor.actor_id && !actor.unrestricted_scope() {
        return Err(problem(404, "SalesDailyReport not found"));
    }
    if s(&current, "status") != "DRAFT" {
        return Err(problem(409, "Only DRAFT report can be updated"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.sales_daily_reports set summary=coalesce($4,summary),next_plan=coalesce($5,next_plan),issues=coalesce($6,issues),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(v)
    .bind(&d.summary)
    .bind(&d.next_plan)
    .bind(&d.issues)
    .execute(&mut *tx)
    .await?;
    conflict(r.rows_affected(), "SalesDailyReport")?;
    audit(&mut *tx, &actor, "DAILY_REPORT_UPDATED", "SalesDailyReport", id, None).await?;
    let row = find(&mut *tx, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn submit_report(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let v = version(&h)?;
    let current = find(&a.pool, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    if s(&current, "owner_id") != actor.actor_id && !actor.unrestricted_scope() {
        return Err(problem(404, "SalesDailyReport not found"));
    }
    if s(&current, "status") != "DRAFT" {
        return Err(problem(409, "Only DRAFT report can be submitted"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.sales_daily_reports set status='SUBMITTED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(v)
    .execute(&mut *tx)
    .await?;
    conflict(r.rows_affected(), "SalesDailyReport")?;
    audit(&mut *tx, &actor, "DAILY_REPORT_SUBMITTED", "SalesDailyReport", id, None).await?;
    let row = find(&mut *tx, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn review_report(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<ReviewInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let v = version(&h)?;
    opt_text("comment", &d.comment, 1000)?;
    let current = find(&a.pool, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    let so = current.get("sales_org_code").and_then(Value::as_str);
    let bu = current.get("business_unit_code").and_then(Value::as_str);
    if !actor.has_data_scope(so, bu) {
        return Err(problem(404, "SalesDailyReport not found"));
    }
    if s(&current, "status") != "SUBMITTED" {
        return Err(problem(409, "Only SUBMITTED report can be reviewed"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.sales_daily_reports set status='REVIEWED',reviewer_id=$4,review_comment=$5,reviewed_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(v)
    .bind(&actor.actor_id)
    .bind(&d.comment)
    .execute(&mut *tx)
    .await?;
    conflict(r.rows_affected(), "SalesDailyReport")?;
    audit(&mut *tx, &actor, "DAILY_REPORT_REVIEWED", "SalesDailyReport", id, d.comment.as_deref()).await?;
    let row = find(&mut *tx, ROW, "sales_daily_reports", "SalesDailyReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}
