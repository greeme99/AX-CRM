// B2B To-Be Manual Phase 2: 주간/월간/Win-Loss/Big-Deal 영업리포트 스냅샷 및 사유 코드 API를 제공한다.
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
    db::{audit, camel, new_id, one_of, opt_text, text, version, ROW},
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, out, page, s, Q},
    App,
};

const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager", "crm:admin"];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const TYPES: &[&str] = &["WEEKLY_PIPELINE", "MONTHLY_SALES", "WIN_LOSS_ANALYSIS", "BIG_DEAL_REVIEW"];

const DEFAULT_WIN_LOSS: &[(&str, &str, &str, &str, i32)] = &[
    ("WIN", "INTERNAL", "WIN_PRODUCT", "경쟁사 대비 우수 상품 & 서비스", 10),
    ("WIN", "INTERNAL", "WIN_PRICE", "경쟁적 가격 제공", 20),
    ("WIN", "INTERNAL", "WIN_PROMOTION", "Promotion을 통한 구매", 30),
    ("WIN", "INTERNAL", "WIN_HISTORY", "기존 Sales 이력 파생 구매", 40),
    ("WIN", "INTERNAL", "WIN_SALES_SKILL", "우수한 영업 역량", 50),
    ("WIN", "EXTERNAL", "WIN_COMP_DROP", "경쟁사의 포기", 60),
    ("WIN", "EXTERNAL", "WIN_LOYALTY", "고객사의 높은 브랜드 충성도", 70),
    ("LOSS", "INTERNAL", "LOSS_PRODUCT", "경쟁사의 우수 상품 & 서비스", 110),
    ("LOSS", "INTERNAL", "LOSS_PRICE", "낮은 가격 경쟁력", 120),
    ("LOSS", "INTERNAL", "LOSS_COMM", "내부 커뮤니케이션 부족", 130),
    ("LOSS", "INTERNAL", "LOSS_SALES_SKILL", "경쟁사 대비 낮은 영업 역량", 140),
    ("LOSS", "EXTERNAL", "LOSS_BRAND", "낮은 브랜드 인지도", 150),
    ("LOSS", "EXTERNAL", "LOSS_COMP_TIE", "경쟁사와 고객사의 강한 유대", 160),
    ("LOSS", "EXTERNAL", "LOSS_DELAY", "고객의 구매 연기", 170),
];

async fn ensure_default_win_loss(pool: &sqlx::PgPool, company_code: &str) -> ApiResult<()> {
    let existing: i64 = sqlx::query_scalar("select count(*) from crm.win_loss_codes where company_code=$1")
        .bind(company_code)
        .fetch_one(pool)
        .await?;
    if existing > 0 {
        return Ok(());
    }
    for (grp, factor, code, label, ord) in DEFAULT_WIN_LOSS {
        sqlx::query(
            "insert into crm.win_loss_codes(id,company_code,code,grp,factor,label,sort_order,updated_by) \
             values($1,$2,$3,$4,$5,$6,$7,'system') on conflict do nothing",
        )
        .bind(new_id())
        .bind(company_code)
        .bind(*code)
        .bind(*grp)
        .bind(*factor)
        .bind(*label)
        .bind(*ord)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// 표준 Win/Loss 사유 코드 조회 (미등록 회사에는 기본 14종을 자동 시드한다).
pub async fn win_loss_codes(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    ensure_default_win_loss(&a.pool, &actor.company_code).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object(\
            'id', id, 'group', grp, 'factor', factor, 'code', code, \
            'label', label, 'sortOrder', sort_order, 'isActive', is_active\
         ) from crm.win_loss_codes where company_code=$1 order by grp desc, sort_order asc, code asc",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": rows }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WinLossCodeInput {
    code: String,
    group: String,
    factor: String,
    label: String,
    sort_order: Option<i32>,
    is_active: Option<bool>,
}

pub async fn upsert_win_loss_code(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<WinLossCodeInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let code = d.code.trim().to_uppercase();
    text("code", &code, 2, 40)?;
    one_of("group", &d.group, &["WIN", "LOSS"])?;
    one_of("factor", &d.factor, &["INTERNAL", "EXTERNAL"])?;
    text("label", &d.label, 1, 200)?;
    let ord = d.sort_order.unwrap_or(100);
    let active = d.is_active.unwrap_or(true);
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    let saved_id: Uuid = sqlx::query_scalar(
        "insert into crm.win_loss_codes(id,company_code,code,grp,factor,label,sort_order,is_active,updated_by) \
         values($1,$2,$3,$4,$5,$6,$7,$8,$9) \
         on conflict (company_code, code) do update \
         set grp=excluded.grp, factor=excluded.factor, label=excluded.label, sort_order=excluded.sort_order, \
             is_active=excluded.is_active, updated_by=excluded.updated_by, updated_at=now() \
         returning id",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(&code)
    .bind(&d.group)
    .bind(&d.factor)
    .bind(d.label.trim())
    .bind(ord)
    .bind(active)
    .bind(&actor.actor_id)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut *tx, &actor, "WIN_LOSS_CODE_UPSERT", "WinLossCode", saved_id, Some(&code)).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({ "id": saved_id, "code": code, "group": d.group, "factor": d.factor, "label": d.label.trim(), "sortOrder": ord, "isActive": active }),
    )
}

pub async fn delete_win_loss_code(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("delete from crm.win_loss_codes where company_code=$1 and id=$2")
        .bind(&actor.company_code)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(problem(404, "Win/Loss code not found"));
    }
    audit(&mut *tx, &actor, "WIN_LOSS_CODE_DELETED", "WinLossCode", id, None).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "deleted": true, "id": id }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerateReportInput {
    report_type: String,
    title: String,
    period_from: NaiveDate,
    period_to: NaiveDate,
    executive_summary: Option<String>,
    issues_and_blockers: Option<String>,
    action_plan: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateReportInput {
    executive_summary: Option<String>,
    issues_and_blockers: Option<String>,
    action_plan: Option<String>,
}

pub async fn list_reports(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let (page_no, size) = page(&q);
    let rtype = q.get("reportType").filter(|v| !v.is_empty()).cloned();
    let total: i64 = sqlx::query_scalar(
        "select count(*) from crm.sales_reports where company_code=$1 and ($2::text is null or report_type=$2)",
    )
    .bind(&actor.company_code)
    .bind(&rtype)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.sales_reports t where t.company_code=$1 and ($2::text is null or t.report_type=$2) order by t.created_at desc limit $3 offset $4",
    )
    .bind(&actor.company_code)
    .bind(&rtype)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn generate_report(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<GenerateReportInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    one_of("reportType", &d.report_type, TYPES)?;
    text("title", &d.title, 1, 200)?;
    if d.period_to < d.period_from {
        return Err(problem(400, "Invalid request").detail("periodTo must be on or after periodFrom"));
    }
    opt_text("executiveSummary", &d.executive_summary, 4000)?;
    opt_text("issuesAndBlockers", &d.issues_and_blockers, 2000)?;
    opt_text("actionPlan", &d.action_plan, 2000)?;

    let snapshot: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'leadCount', (select count(*) from crm.leads where company_code=$1 and created_at::date between $2 and $3), \
            'oppCount', (select count(*) from crm.opportunities where company_code=$1 and created_at::date between $2 and $3), \
            'wonCount', (select count(*) from crm.opportunities where company_code=$1 and status='WON'), \
            'lostCount', (select count(*) from crm.opportunities where company_code=$1 and status='LOST'), \
            'pipelineAmountKrw', (select coalesce(sum(coalesce(expected_amount_krw, expected_amount)), 0)::text from crm.opportunities where company_code=$1 and status='OPEN'), \
            'interactionCount', (select count(*) from crm.interactions where company_code=$1 and occurred_at::date between $2 and $3)\
         )",
    )
    .bind(&actor.company_code)
    .bind(d.period_from)
    .bind(d.period_to)
    .fetch_one(&a.pool)
    .await?;

    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query(
        "insert into crm.sales_reports(id,company_code,report_type,title,period_from,period_to,metrics_snapshot,executive_summary,issues_and_blockers,action_plan,created_by) \
         values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(&d.report_type)
    .bind(&d.title)
    .bind(d.period_from)
    .bind(d.period_to)
    .bind(&snapshot)
    .bind(&d.executive_summary)
    .bind(&d.issues_and_blockers)
    .bind(&d.action_plan)
    .bind(&actor.actor_id)
    .execute(&mut *tx)
    .await?;
    audit(&mut *tx, &actor, "SALES_REPORT_GENERATED", "SalesReport", id, Some(&d.title)).await?;
    let row = find(&mut *tx, ROW, "sales_reports", "SalesReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn update_report(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<UpdateReportInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let v = version(&h)?;
    opt_text("executiveSummary", &d.executive_summary, 4000)?;
    opt_text("issuesAndBlockers", &d.issues_and_blockers, 2000)?;
    opt_text("actionPlan", &d.action_plan, 2000)?;
    let current = find(&a.pool, ROW, "sales_reports", "SalesReport", id, &actor.company_code).await?;
    if s(&current, "status") != "DRAFT" {
        return Err(problem(409, "Only DRAFT report can be edited"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.sales_reports set executive_summary=coalesce($4,executive_summary),issues_and_blockers=coalesce($5,issues_and_blockers),action_plan=coalesce($6,action_plan),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(v)
    .bind(&d.executive_summary)
    .bind(&d.issues_and_blockers)
    .bind(&d.action_plan)
    .execute(&mut *tx)
    .await?;
    conflict(r.rows_affected(), "SalesReport")?;
    let row = find(&mut *tx, ROW, "sales_reports", "SalesReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn publish_report(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let v = version(&h)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.sales_reports set status='PUBLISHED',published_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and status='DRAFT'",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(v)
    .execute(&mut *tx)
    .await?;
    conflict(r.rows_affected(), "SalesReport")?;
    audit(&mut *tx, &actor, "SALES_REPORT_PUBLISHED", "SalesReport", id, None).await?;
    let row = find(&mut *tx, ROW, "sales_reports", "SalesReport", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}
