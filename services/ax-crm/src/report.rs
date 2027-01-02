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

/// 표준 Win/Loss 사유 코드 14종 (B2B To-Be Manual p.44)을 반환한다.
pub async fn win_loss_codes(actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    out(
        StatusCode::OK,
        json!({
            "items": [
                { "group": "WIN", "factor": "INTERNAL", "code": "WIN_PRODUCT", "label": "경쟁사 대비 우수 상품 & 서비스" },
                { "group": "WIN", "factor": "INTERNAL", "code": "WIN_PRICE", "label": "경쟁적 가격 제공" },
                { "group": "WIN", "factor": "INTERNAL", "code": "WIN_PROMOTION", "label": "Promotion을 통한 구매" },
                { "group": "WIN", "factor": "INTERNAL", "code": "WIN_HISTORY", "label": "기존 Sales 이력 파생 구매" },
                { "group": "WIN", "factor": "INTERNAL", "code": "WIN_SALES_SKILL", "label": "우수한 영업 역량" },
                { "group": "WIN", "factor": "EXTERNAL", "code": "WIN_COMP_DROP", "label": "경쟁사의 포기" },
                { "group": "WIN", "factor": "EXTERNAL", "code": "WIN_LOYALTY", "label": "고객사의 높은 브랜드 충성도" },
                { "group": "LOSS", "factor": "INTERNAL", "code": "LOSS_PRODUCT", "label": "경쟁사의 우수 상품 & 서비스" },
                { "group": "LOSS", "factor": "INTERNAL", "code": "LOSS_PRICE", "label": "낮은 가격 경쟁력" },
                { "group": "LOSS", "factor": "INTERNAL", "code": "LOSS_COMM", "label": "내부 커뮤니케이션 부족" },
                { "group": "LOSS", "factor": "INTERNAL", "code": "LOSS_SALES_SKILL", "label": "경쟁사 대비 낮은 영업 역량" },
                { "group": "LOSS", "factor": "EXTERNAL", "code": "LOSS_BRAND", "label": "낮은 브랜드 인지도" },
                { "group": "LOSS", "factor": "EXTERNAL", "code": "LOSS_COMP_TIE", "label": "경쟁사와 고객사의 강한 유대" },
                { "group": "LOSS", "factor": "EXTERNAL", "code": "LOSS_DELAY", "label": "고객의 구매 연기" }
            ]
        }),
    )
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
