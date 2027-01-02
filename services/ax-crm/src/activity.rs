// B2B To-Be Manual Phase 3: Lead BANT+Partner 평가, Opportunity Stage별 체크리스트(Exit Activity), My Task API를 제공한다.
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{audit, camel, new_id, one_of, opt_text, ROW},
    problem::{problem, ApiResult, Body},
    sales::{find, out},
    App,
};

const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager", "crm:admin", "crm:partner-sales"];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];

const STAGE_TEMPLATES: &[(&str, &str, &str, &str, bool)] = &[
    ("DISCOVERY", "FIRST_CONTACT", "고객과 최초 접촉", "PARTNER", false),
    ("DISCOVERY", "DECISION_MAKER", "고객 구매 결정자 확인", "PARTNER", false),
    ("DISCOVERY", "PURCHASE_PLAN", "고객 구매 계획(예산) 확인", "PARTNER", false),
    ("DISCOVERY", "RFP_RECEIVED", "RFP / RFQ 수령", "PARTNER", true),
    ("PROPOSAL", "OFFERING_DEFINED", "고객 상세 Offering 정의", "INTERNAL", true),
    ("PROPOSAL", "PRICING_REVIEW", "Pricing 검토", "INTERNAL", false),
    ("PROPOSAL", "DELIVERY_AGREED", "납기 일정 협의", "PARTNER", true),
    ("PROPOSAL", "TEST_RESULT", "샘플 / Test 결과 등록", "PARTNER", false),
    ("PROPOSAL", "PROPOSAL_SUBMIT", "제안서(견적서) 작성 및 제출", "PARTNER", false),
    ("NEGOTIATION", "PRICING_CONFIRMED", "Pricing 확정", "INTERNAL", false),
    ("NEGOTIATION", "WIN_LOSS_RESULT", "Win / Loss 결과 등록", "PARTNER", true),
    ("WON", "WIN_LOSS_ANALYSIS", "Win / Loss 사유 분석", "INTERNAL", false),
    ("WON", "ROLLOUT_PLAN", "Roll-Out 계획 수립", "PARTNER", false),
    ("WON", "CONTRACT_SIGNED", "계약 체결", "PARTNER", true),
    ("WON", "PROFILE_UPDATE", "고객 정보 Update", "INTERNAL", false),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BantInput {
    need: bool,
    budget: bool,
    timing: String,
    partner_contact_intention: bool,
}

/// Lead BANT + Partner 접촉 의사 4항목 평가 및 HOT/WARM/COLD 등급 자동 산정 (p.33).
pub async fn evaluate_bant(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Body(d): Body<BantInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    one_of("timing", &d.timing, &["WITHIN_6M", "OVER_6M"])?;
    let mut score = 0;
    if d.need { score += 1; }
    if d.budget { score += 1; }
    if d.timing == "WITHIN_6M" { score += 1; }
    if d.partner_contact_intention { score += 1; }
    let grade = match score {
        3..=4 => "HOT",
        2 => "WARM",
        _ => "COLD",
    };
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query(
        "update crm.leads set bant_need=$3,bant_budget=$4,bant_timing=$5,partner_contact_intention=$6,qualification_grade=$7,updated_at=now() where id=$1 and company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(d.need)
    .bind(d.budget)
    .bind(&d.timing)
    .bind(d.partner_contact_intention)
    .bind(grade)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(problem(404, "Lead not found"));
    }
    let note = format!("grade={grade} score={score}/4");
    audit(&mut *tx, &actor, "LEAD_BANT_EVALUATED", "Lead", id, Some(&note)).await?;
    let row = find(&mut *tx, ROW, "leads", "Lead", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "lead": row, "score": score, "grade": grade }))
}

async fn ensure_default_templates(pool: &sqlx::PgPool, company_code: &str) -> ApiResult<()> {
    let existing: i64 = sqlx::query_scalar(
        "select count(*) from crm.stage_activity_templates where company_code=$1",
    )
    .bind(company_code)
    .fetch_one(pool)
    .await?;
    if existing > 0 {
        return Ok(());
    }
    for (idx, (stage, code, title, resp, req)) in STAGE_TEMPLATES.iter().enumerate() {
        sqlx::query(
            "insert into crm.stage_activity_templates(id,company_code,stage,activity_code,title,responsibility,is_exit_required,sort_order,updated_by) \
             values($1,$2,$3,$4,$5,$6,$7,$8,'system') on conflict do nothing",
        )
        .bind(new_id())
        .bind(company_code)
        .bind(*stage)
        .bind(*code)
        .bind(*title)
        .bind(*resp)
        .bind(*req)
        .bind((idx as i32 + 1) * 10)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn list_templates(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    ensure_default_templates(&a.pool, &actor.company_code).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.stage_activity_templates t where t.company_code=$1 \
         order by case t.stage when 'DISCOVERY' then 1 when 'PROPOSAL' then 2 when 'NEGOTIATION' then 3 else 4 end, t.sort_order asc, t.activity_code asc",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": camel(Value::Array(rows)) }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateInput {
    stage: String,
    activity_code: String,
    title: String,
    responsibility: String,
    is_exit_required: Option<bool>,
    sort_order: Option<i32>,
    is_active: Option<bool>,
}

pub async fn upsert_template(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<TemplateInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    one_of("stage", &d.stage, &["DISCOVERY", "PROPOSAL", "NEGOTIATION", "WON"])?;
    let code = d.activity_code.trim().to_uppercase();
    if code.len() < 2 || code.len() > 40 {
        return Err(problem(400, "Invalid request").detail("activityCode must be 2..40 chars"));
    }
    if d.title.trim().is_empty() || d.title.trim().len() > 200 {
        return Err(problem(400, "Invalid request").detail("title must be 1..200 chars"));
    }
    one_of("responsibility", &d.responsibility, &["CRM", "PARTNER", "INTERNAL"])?;
    let req = d.is_exit_required.unwrap_or(false);
    let ord = d.sort_order.unwrap_or(100);
    let active = d.is_active.unwrap_or(true);
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    let saved_id: Uuid = sqlx::query_scalar(
        "insert into crm.stage_activity_templates(id,company_code,stage,activity_code,title,responsibility,is_exit_required,sort_order,is_active,updated_by) \
         values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) \
         on conflict (company_code, stage, activity_code) do update \
         set title=excluded.title, responsibility=excluded.responsibility, is_exit_required=excluded.is_exit_required, \
             sort_order=excluded.sort_order, is_active=excluded.is_active, updated_by=excluded.updated_by, updated_at=now() \
         returning id",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(&d.stage)
    .bind(&code)
    .bind(d.title.trim())
    .bind(&d.responsibility)
    .bind(req)
    .bind(ord)
    .bind(active)
    .bind(&actor.actor_id)
    .fetch_one(&mut *tx)
    .await?;
    let note = format!("{}:{}", d.stage, code);
    audit(&mut *tx, &actor, "STAGE_TEMPLATE_UPSERT", "StageTemplate", saved_id, Some(&note)).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({ "id": saved_id, "stage": d.stage, "activityCode": code, "title": d.title.trim(), "responsibility": d.responsibility, "isExitRequired": req, "sortOrder": ord, "isActive": active }),
    )
}

pub async fn delete_template(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("delete from crm.stage_activity_templates where company_code=$1 and id=$2")
        .bind(&actor.company_code)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(problem(404, "Stage template not found"));
    }
    audit(&mut *tx, &actor, "STAGE_TEMPLATE_DELETED", "StageTemplate", id, None).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "deleted": true, "id": id }))
}

/// Opportunity Stage별 체크리스트 조회 (없으면 MDM 템플릿 기준으로 자동 생성).
pub async fn list_activities(
    State(a): State<App>,
    actor: Actor,
    Path(opp_id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.read()?;
    let owner: Option<String> = sqlx::query_scalar(
        "select owner_id from crm.opportunities where company_code=$1 and id=$2",
    )
    .bind(&actor.company_code)
    .bind(opp_id)
    .fetch_optional(&a.pool)
    .await?;
    let owner = owner.ok_or_else(|| problem(404, "Opportunity not found"))?;
    ensure_default_templates(&a.pool, &actor.company_code).await?;
    let templates: Vec<(String, String, String, String, bool)> = sqlx::query_as(
        "select stage, activity_code, title, responsibility, is_exit_required from crm.stage_activity_templates where company_code=$1 and is_active=true order by sort_order asc",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    for (stage, code, title, resp, req) in templates {
        sqlx::query(
            "insert into crm.opportunity_activities(id,company_code,opportunity_id,stage,activity_code,title,responsibility,is_exit_required,assignee_id) \
             values($1,$2,$3,$4,$5,$6,$7,$8,$9) on conflict do nothing",
        )
        .bind(new_id())
        .bind(&actor.company_code)
        .bind(opp_id)
        .bind(stage)
        .bind(code)
        .bind(title)
        .bind(resp)
        .bind(req)
        .bind(&owner)
        .execute(&a.pool)
        .await?;
    }
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.opportunity_activities t where t.company_code=$1 and t.opportunity_id=$2 \
         order by case t.stage when 'DISCOVERY' then 1 when 'PROPOSAL' then 2 when 'NEGOTIATION' then 3 else 4 end, t.is_exit_required desc, t.created_at asc",
    )
    .bind(&actor.company_code)
    .bind(opp_id)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": camel(Value::Array(rows)) }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompleteActivityInput {
    status: String,
    result_note: Option<String>,
}

pub async fn complete_activity(
    State(a): State<App>,
    actor: Actor,
    Path((opp_id, activity_id)): Path<(Uuid, Uuid)>,
    Body(d): Body<CompleteActivityInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    one_of("status", &d.status, &["DONE", "NA", "PENDING"])?;
    opt_text("resultNote", &d.result_note, 1000)?;
    let row: Option<Value> = sqlx::query_scalar(
        "update crm.opportunity_activities set status=$4, result_note=$5, completed_by=case when $4='PENDING' then null else $6 end, completed_at=case when $4='PENDING' then null else now() end \
         where company_code=$1 and opportunity_id=$2 and id=$3 returning to_jsonb(opportunity_activities)",
    )
    .bind(&actor.company_code)
    .bind(opp_id)
    .bind(activity_id)
    .bind(&d.status)
    .bind(&d.result_note)
    .bind(&actor.actor_id)
    .fetch_optional(&a.pool)
    .await?;
    row.map(|v| out(StatusCode::OK, camel(v))).unwrap_or_else(|| Err(problem(404, "Activity not found")))
}

/// 로그인 사용자에게 할당된 미완료 My Task 목록을 반환한다 (p.40).
pub async fn my_tasks(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select a.id, a.opportunity_id, o.name as opportunity_name, a.stage, a.title, a.responsibility, a.is_exit_required, a.status \
            from crm.opportunity_activities a \
            join crm.opportunities o on o.id=a.opportunity_id and o.company_code=a.company_code \
            where a.company_code=$1 and a.assignee_id=$2 and a.status='PENDING' and o.status='OPEN' \
            order by a.is_exit_required desc, a.created_at asc limit 20\
         ) t",
    )
    .bind(&actor.company_code)
    .bind(&actor.actor_id)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": camel(Value::Array(rows)) }))
}
