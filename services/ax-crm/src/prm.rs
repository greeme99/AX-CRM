// PRM MVP Deal Registration 등록·조회 API를 제공한다.
use axum::{extract::State, http::StatusCode, response::Response};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, currency, event, new_id, one_of, opt_text, text, version},
    fx, policy,
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, find_scoped, out, page, require_customer_scope, status_filter, Q},
    App,
};

const PARTNER_WRITERS: &[&str] = &[
    "crm:partner-sales",
    "crm:sales-representative",
    "crm:sales-manager",
    "crm:admin",
];
const DEAL_READERS: &[&str] = &[
    "crm:partner-sales",
    "crm:sales-representative",
    "crm:sales-manager",
    "crm:admin",
];
const REVIEWERS: &[&str] = &["crm:sales-manager", "crm:admin"];
const DECISIONS: &[&str] = &["APPROVE", "REJECT", "CONFLICT"];
const DISTRIBUTION_MANAGERS: &[&str] = &["crm:sales-manager", "crm:admin"];
const QUOTE_WRITERS: &[&str] = &[
    "crm:partner-sales",
    "crm:sales-representative",
    "crm:sales-manager",
    "crm:admin",
];
const QUOTE_REVIEWERS: &[&str] = &["crm:sales-manager", "crm:admin"];
const QUOTE_DECISIONS: &[&str] = &["APPROVE", "REJECT"];
const QUOTE_STATUSES: &[&str] = &["DRAFT", "SUBMITTED", "APPROVED", "REJECTED"];
const QUOTE_ORDER_STATUSES: &[&str] = &["NOT_REQUESTED", "PENDING", "ACCEPTED", "REJECTED"];
const QUOTE_HISTORY_ACTIONS: &[&str] = &[
    "PARTNER_QUOTE_DRAFT_CREATED",
    "PARTNER_QUOTE_DRAFT_UPDATED",
    "PARTNER_QUOTE_SUBMITTED",
    "PARTNER_QUOTE_APPROVED",
    "PARTNER_QUOTE_REJECTED",
    "ERP_HANDOFF_REQUESTED_FROM_QUOTE",
];
const ASSIGNMENT_STATUSES: &[&str] = &["ASSIGNED", "ACCEPTED", "DECLINED", "EXPIRED"];
const DEAL_STATUSES: &[&str] = &["SUBMITTED", "UNDER_REVIEW", "APPROVED", "REJECTED", "CONFLICT", "CONVERTED"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DealRegistrationInput {
    erp_customer_id: Option<Uuid>,
    prospect_name: String,
    product_id: Option<Uuid>,
    territory_code: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    expected_amount: Option<String>,
    currency: Option<String>,
    expected_close_date: Option<NaiveDate>,
}

impl DealRegistrationInput {
    fn validate(&self) -> ApiResult<String> {
        text("prospectName", &self.prospect_name, 1, 200)?;
        opt_text("territoryCode", &self.territory_code, 32)?;
        opt_text("salesOrgCode", &self.sales_org_code, 32)?;
        opt_text("businessUnitCode", &self.business_unit_code, 32)?;
        amount(&self.expected_amount)?;
        currency(self.currency.as_deref().unwrap_or("KRW"))
    }
}

fn manager(actor: &Actor) -> bool {
    actor.has_role("crm:sales-manager")
        || actor.has_role("crm:admin")
        || actor.has_role("platform:executive")
}

/// 매니저는 자기 영업조직·사업부 범위의 Deal Registration만 조회·심사한다(전사는 admin·executive).
/// `list`의 SQL 조건은 이 규칙에 등록자 본인 건을 더한 것이다.
fn can_review_deal(
    actor: &Actor,
    sales_org_code: Option<&str>,
    business_unit_code: Option<&str>,
) -> bool {
    manager(actor) && actor.has_data_scope(sales_org_code, business_unit_code)
}

fn scope(actor: &Actor, input: &DealRegistrationInput) -> ApiResult<()> {
    if actor.unrestricted_scope()
        || actor.has_data_scope(
            input.sales_org_code.as_deref(),
            input.business_unit_code.as_deref(),
        )
    {
        Ok(())
    } else {
        Err(problem(403, "Forbidden").detail("sales or business unit scope is required"))
    }
}

/// `t`(대상 건)와 겹치는 다른 등록자의 보호 중(`d2`) 건 조건. 보호기간은 사용 시점에 판정하며,
/// 전환(CONVERTED) 후에도 보호기간은 유지된다. 고객은 ERP 고객 ID 또는 prospect 이름, 제품은 같거나 한쪽이 비면 겹친다.
/// ponytail: 제품군 기준은 MDM 제품군 계약 이후 product_id 비교를 대체한다.
const PROTECTED_OVERLAP: &str = "d2.company_code=t.company_code and d2.id<>t.id and d2.submitted_by<>t.submitted_by and d2.status in ('APPROVED','CONVERTED') and d2.protection_until >= current_date and ((t.erp_customer_id is not null and d2.erp_customer_id=t.erp_customer_id) or lower(d2.prospect_name)=lower(t.prospect_name)) and (t.product_id is null or d2.product_id is null or d2.product_id=t.product_id)";

fn row() -> String {
    format!("to_jsonb(t) || jsonb_build_object('duplicate_candidate_count', (select count(*) from crm.partner_deal_registrations d2 where d2.company_code=t.company_code and d2.id<>t.id and d2.status in ('SUBMITTED','UNDER_REVIEW','APPROVED') and ((t.erp_customer_id is not null and d2.erp_customer_id=t.erp_customer_id) or lower(d2.prospect_name)=lower(t.prospect_name)))) || jsonb_build_object('protected_conflict_count', (select count(*) from crm.partner_deal_registrations d2 where {PROTECTED_OVERLAP}))")
}

pub async fn list(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    let status = status_filter(&q.0, DEAL_STATUSES)?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    // 본인 등록분 또는 can_review_deal 규칙(범위 내 매니저, 전사는 admin·executive만).
    let filter = "t.company_code=$1 and (t.submitted_by=$2 or ($3 and ($4 or t.sales_org_code = any($5) or t.business_unit_code = any($6)))) and ($7 is null or t.status=$7)";
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.partner_deal_registrations t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(&actor.actor_id)
    .bind(manager(&actor))
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .fetch_one(&a.pool)
    .await?;
    let sql = format!("select {} from crm.partner_deal_registrations t where {filter} order by t.created_at desc limit $8 offset $9", row());
    let items = sqlx::query_scalar::<_, Value>(&sql)
        .bind(&actor.company_code)
        .bind(&actor.actor_id)
        .bind(manager(&actor))
        .bind(actor.unrestricted_scope())
        .bind(&actor.sales_org_codes)
        .bind(&actor.business_unit_codes)
        .bind(&status)
        .bind(size)
        .bind(offset)
        .fetch_all(&a.pool)
        .await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page_no, "size": size, "total": total}),
    )
}

pub async fn create(
    State(a): State<App>,
    actor: Actor,
    Body(input): Body<DealRegistrationInput>,
) -> ApiResult<Response> {
    actor.require(PARTNER_WRITERS)?;
    let cur = input.validate()?;
    scope(&actor, &input)?;
    if let Some(customer) = input.erp_customer_id {
        require_customer_scope(&a.pool, &actor, customer).await?;
    }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.partner_deal_registrations(id,company_code,submitted_by,erp_customer_id,prospect_name,product_id,territory_code,sales_org_code,business_unit_code,expected_amount,currency,expected_close_date) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::numeric,$11,$12)")
        .bind(id).bind(&actor.company_code).bind(&actor.actor_id).bind(input.erp_customer_id).bind(&input.prospect_name).bind(input.product_id)
        .bind(&input.territory_code).bind(&input.sales_org_code).bind(&input.business_unit_code).bind(&input.expected_amount).bind(&cur).bind(input.expected_close_date)
        .execute(&mut *tx).await?;
    audit(
        &mut *tx,
        &actor,
        "PARTNER_DEAL_REGISTERED",
        "PartnerDealRegistration",
        id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.partner.deal-registration.requested.v1", json!({
        "dealRegistrationId": id, "companyCode": actor.company_code, "submittedBy": actor.actor_id,
        "erpCustomerId": input.erp_customer_id, "prospectName": input.prospect_name, "productId": input.product_id,
        "salesOrgCode": input.sales_org_code, "businessUnitCode": input.business_unit_code,
    })).await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_deal_registrations t where t.id=$1 and t.company_code=$2",
        row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::CREATED, result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DealReview {
    decision: String,
    reason: Option<String>,
    protection_until: Option<NaiveDate>,
}

impl DealReview {
    fn validate(&self) -> ApiResult<()> {
        one_of("decision", &self.decision, DECISIONS)?;
        opt_text("reason", &self.reason, 1000)?;
        match self.decision.as_str() {
            "APPROVE" if self.protection_until.is_none() => Err(problem(400, "Invalid request")
                .detail("protectionUntil is required when approving")),
            "REJECT" | "CONFLICT" if self.reason.as_deref().is_none_or(|v| v.trim().is_empty()) => {
                Err(problem(400, "Invalid request")
                    .detail("reason is required when rejecting or marking conflict"))
            }
            _ => Ok(()),
        }
    }
}

pub async fn review(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    Body(input): Body<DealReview>,
) -> ApiResult<Response> {
    actor.require(REVIEWERS)?;
    input.validate()?;
    let expected = version(&headers)?;
    let current = find(
        &a.pool,
        "to_jsonb(t)",
        "partner_deal_registrations",
        "Deal Registration",
        id,
        &actor.company_code,
    )
    .await?;
    // 범위 밖 건은 존재 여부를 노출하지 않도록 404로 응답한다.
    if !can_review_deal(
        &actor,
        current.get("sales_org_code").and_then(Value::as_str),
        current.get("business_unit_code").and_then(Value::as_str),
    ) {
        return Err(problem(404, "Deal Registration not found"));
    }
    if !matches!(
        current.get("status").and_then(Value::as_str),
        Some("SUBMITTED" | "UNDER_REVIEW")
    ) {
        return Err(problem(
            409,
            "Deal Registration cannot be reviewed from current status",
        ));
    }
    let status = match input.decision.as_str() {
        "APPROVE" => "APPROVED",
        "REJECT" => "REJECTED",
        _ => "CONFLICT",
    };
    let mut tx = a.pool.begin().await?;
    // ponytail: 겹치는 두 건을 동시에 승인하는 경합은 막지 않는다. 필요해지면 고객 단위 advisory lock을 추가한다.
    if status == "APPROVED" {
        let overlapped: bool = sqlx::query_scalar(&format!("select exists (select 1 from crm.partner_deal_registrations t join crm.partner_deal_registrations d2 on {PROTECTED_OVERLAP} where t.id=$1 and t.company_code=$2)"))
            .bind(id).bind(&actor.company_code).fetch_one(&mut *tx).await?;
        if overlapped {
            return Err(problem(
                409,
                "Deal Registration overlaps an active partner protection",
            )
            .detail("reject or mark conflict instead of approving"));
        }
    }
    let updated = sqlx::query("update crm.partner_deal_registrations set status=$4,conflict_reason=$5,protection_until=$6,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and status in ('SUBMITTED','UNDER_REVIEW')")
        .bind(id).bind(&actor.company_code).bind(expected).bind(status).bind(&input.reason).bind(input.protection_until)
        .execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Deal Registration")?;
    audit(
        &mut *tx,
        &actor,
        &format!("PARTNER_DEAL_{status}"),
        "PartnerDealRegistration",
        id,
        input.reason.as_deref(),
    )
    .await?;
    event(&mut *tx, &format!("com.ax.crm.partner.deal-registration.{}.v1", status.to_ascii_lowercase()), json!({
        "dealRegistrationId": id, "companyCode": actor.company_code, "reviewedBy": actor.actor_id,
        "reason": input.reason, "protectionUntil": input.protection_until,
    })).await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_deal_registrations t where t.id=$1 and t.company_code=$2",
        row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, result)
}

/// convert 조회 행: status, submitted_by, prospect_name, erp_customer_id, product_id,
/// expected_amount(text), currency, expected_close_date, sales_org_code, business_unit_code
type DealConversionRow = (
    String,
    String,
    String,
    Option<Uuid>,
    Option<Uuid>,
    Option<String>,
    String,
    Option<NaiveDate>,
    Option<String>,
    Option<String>,
);

pub async fn convert(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
) -> ApiResult<Response> {
    actor.require(PARTNER_WRITERS)?;
    let expected = version(&headers)?;
    let owner: Option<&str> = (!manager(&actor)).then_some(actor.actor_id.as_str());
    let mut tx = a.pool.begin().await?;
    let current: DealConversionRow = sqlx::query_as("select status,submitted_by,prospect_name,erp_customer_id,product_id,expected_amount::text,currency,expected_close_date,sales_org_code,business_unit_code from crm.partner_deal_registrations where id=$1 and company_code=$2 and ($3::text is null or submitted_by=$3) for update")
        .bind(id).bind(&actor.company_code).bind(owner).fetch_optional(&mut *tx).await?
        .ok_or_else(|| problem(404, "Deal Registration not found"))?;
    if current.0 != "APPROVED" {
        return Err(problem(
            409,
            "Only approved Deal Registration can be converted",
        ));
    }
    if !actor.has_data_scope(current.8.as_deref(), current.9.as_deref()) {
        return Err(problem(403, "Forbidden").detail("sales or business unit scope is required"));
    }
    let opportunity_id = new_id();
    sqlx::query("insert into crm.opportunities(id,company_code,erp_customer_id,name,expected_amount,currency,expected_close_date,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,coalesce($5::numeric,0),$6,$7,$8,$9,$10)")
        .bind(opportunity_id).bind(&actor.company_code).bind(current.3).bind(&current.2).bind(&current.5).bind(&current.6).bind(current.7).bind(&current.8).bind(&current.9).bind(&current.1)
        .execute(&mut *tx).await?;
    fx::fix_opportunity(&mut tx, opportunity_id).await?;
    let updated = sqlx::query("update crm.partner_deal_registrations set status='CONVERTED',opportunity_id=$4,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and status='APPROVED'")
        .bind(id).bind(&actor.company_code).bind(expected).bind(opportunity_id).execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Deal Registration")?;
    audit(
        &mut *tx,
        &actor,
        "PARTNER_DEAL_CONVERTED",
        "PartnerDealRegistration",
        id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.partner.deal-registration.converted.v1", json!({
        "dealRegistrationId": id, "opportunityId": opportunity_id, "companyCode": actor.company_code,
    })).await?;
    let deal: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_deal_registrations t where t.id=$1 and t.company_code=$2",
        row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    let opportunity: Value = sqlx::query_scalar("select to_jsonb(t) || jsonb_build_object('expected_amount', t.expected_amount::text) from crm.opportunities t where t.id=$1 and t.company_code=$2")
        .bind(opportunity_id).bind(&actor.company_code).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({"dealRegistration": deal, "opportunity": opportunity}),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadAssignmentInput {
    assignee_id: String,
    accept_by: DateTime<Utc>,
}

impl LeadAssignmentInput {
    fn validate(&self) -> ApiResult<()> {
        text("assigneeId", &self.assignee_id, 1, 100)?;
        if self.accept_by <= Utc::now() {
            return Err(problem(400, "Invalid request").detail("acceptBy must be in the future"));
        }
        Ok(())
    }
}

pub async fn assign_lead(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    Body(input): Body<LeadAssignmentInput>,
) -> ApiResult<Response> {
    actor.require(DISTRIBUTION_MANAGERS)?;
    input.validate()?;
    find_scoped(&a.pool, "to_jsonb(t)", "leads", "Lead", id, &actor).await?;
    let expected = version(&headers)?;
    let assignment_id = new_id();
    let mut tx = a.pool.begin().await?;
    // 수락 기한이 지난 미수락 배정은 사용 시점에 EXPIRED로 닫아 재배정을 허용한다.
    sqlx::query("update crm.partner_lead_assignments set status='EXPIRED' where company_code=$1 and lead_id=$2 and status='ASSIGNED' and accept_by<=now()")
        .bind(&actor.company_code).bind(id).execute(&mut *tx).await?;
    sqlx::query("insert into crm.partner_lead_assignments(id,company_code,lead_id,assigned_to,assigned_by,accept_by) values($1,$2,$3,$4,$5,$6)")
        .bind(assignment_id).bind(&actor.company_code).bind(id).bind(&input.assignee_id).bind(&actor.actor_id).bind(input.accept_by)
        .execute(&mut *tx).await?;
    let updated = sqlx::query("update crm.leads set owner_id=$4,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(expected).bind(&input.assignee_id).execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Lead")?;
    audit(&mut *tx, &actor, "PARTNER_LEAD_ASSIGNED", "Lead", id, None).await?;
    event(&mut *tx, "com.ax.crm.partner.lead.assigned.v1", json!({
        "assignmentId": assignment_id, "leadId": id, "companyCode": actor.company_code,
        "assignedTo": input.assignee_id, "assignedBy": actor.actor_id, "acceptBy": input.accept_by,
    })).await?;
    let assignment: Value = sqlx::query_scalar("select to_jsonb(t) from crm.partner_lead_assignments t where t.id=$1 and t.company_code=$2")
        .bind(assignment_id).bind(&actor.company_code).fetch_one(&mut *tx).await?;
    let lead: Value = sqlx::query_scalar(
        "select to_jsonb(t) from crm.leads t where t.id=$1 and t.company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(
        StatusCode::CREATED,
        json!({"assignment": assignment, "lead": lead}),
    )
}

pub async fn list_lead_assignments(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(lead_id): axum::extract::Path<Uuid>,
    q: Q,
) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    find_scoped(&a.pool, "to_jsonb(t)", "leads", "Lead", lead_id, &actor).await?;
    sqlx::query("update crm.partner_lead_assignments set status='EXPIRED' where company_code=$1 and lead_id=$2 and status='ASSIGNED' and accept_by<=now()")
        .bind(&actor.company_code).bind(lead_id).execute(&a.pool).await?;
    let status = status_filter(&q.0, ASSIGNMENT_STATUSES)?;
    let (page_no, size) = page(&q.0);
    let offset = (page_no - 1) * size;
    let manager_scope = manager(&actor);
    let filter = "company_code=$1 and lead_id=$2 and ($3 or assigned_to=$4) and ($5 is null or status=$5)";
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.partner_lead_assignments where {filter}"))
        .bind(&actor.company_code).bind(lead_id).bind(manager_scope).bind(&actor.actor_id).bind(&status)
        .fetch_one(&a.pool).await?;
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(t) from crm.partner_lead_assignments t where {filter} order by t.created_at desc limit $6 offset $7"))
        .bind(&actor.company_code).bind(lead_id).bind(manager_scope).bind(&actor.actor_id).bind(&status).bind(size).bind(offset)
        .fetch_all(&a.pool).await?;
    out(StatusCode::OK, json!({"items": items, "page": page_no, "size": size, "total": total}))
}

pub async fn accept_lead_assignment(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path((lead_id, assignment_id)): axum::extract::Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    actor.require(&[
        "crm:partner-sales",
        "crm:sales-representative",
        "crm:sales-manager",
        "crm:admin",
    ])?;
    let mut tx = a.pool.begin().await?;
    sqlx::query("update crm.partner_lead_assignments set status='EXPIRED' where company_code=$1 and lead_id=$2 and status='ASSIGNED' and accept_by<=now()")
        .bind(&actor.company_code).bind(lead_id).execute(&mut *tx).await?;
    let updated = sqlx::query("update crm.partner_lead_assignments set status='ACCEPTED',accepted_at=now() where id=$1 and lead_id=$2 and company_code=$3 and assigned_to=$4 and status='ASSIGNED' and accept_by>now()")
        .bind(assignment_id).bind(lead_id).bind(&actor.company_code).bind(&actor.actor_id).execute(&mut *tx).await?;
    if updated.rows_affected() != 1 {
        return Err(problem(409, "Lead assignment cannot be accepted"));
    }
    audit(
        &mut *tx,
        &actor,
        "PARTNER_LEAD_ACCEPTED",
        "Lead",
        lead_id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.partner.lead.assignment.accepted.v1", json!({
        "assignmentId": assignment_id, "leadId": lead_id, "companyCode": actor.company_code, "acceptedBy": actor.actor_id,
    })).await?;
    let assignment: Value = sqlx::query_scalar("select to_jsonb(t) from crm.partner_lead_assignments t where t.id=$1 and t.company_code=$2")
        .bind(assignment_id).bind(&actor.company_code).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    out(StatusCode::OK, assignment)
}

pub async fn decline_lead_assignment(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path((lead_id, assignment_id)): axum::extract::Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    actor.require(&[
        "crm:partner-sales",
        "crm:sales-representative",
        "crm:sales-manager",
        "crm:admin",
    ])?;
    let mut tx = a.pool.begin().await?;
    sqlx::query("update crm.partner_lead_assignments set status='EXPIRED' where company_code=$1 and lead_id=$2 and status='ASSIGNED' and accept_by<=now()")
        .bind(&actor.company_code).bind(lead_id).execute(&mut *tx).await?;
    let updated = sqlx::query("update crm.partner_lead_assignments set status='DECLINED' where id=$1 and lead_id=$2 and company_code=$3 and assigned_to=$4 and status='ASSIGNED' and accept_by>now()")
        .bind(assignment_id).bind(lead_id).bind(&actor.company_code).bind(&actor.actor_id).execute(&mut *tx).await?;
    if updated.rows_affected() != 1 {
        return Err(problem(409, "Lead assignment cannot be declined"));
    }
    audit(
        &mut *tx,
        &actor,
        "PARTNER_LEAD_DECLINED",
        "Lead",
        lead_id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.partner.lead.assignment.declined.v1", json!({
        "assignmentId": assignment_id, "leadId": lead_id, "companyCode": actor.company_code, "declinedBy": actor.actor_id,
    })).await?;
    let assignment: Value = sqlx::query_scalar("select to_jsonb(t) from crm.partner_lead_assignments t where t.id=$1 and t.company_code=$2")
        .bind(assignment_id).bind(&actor.company_code).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    out(StatusCode::OK, assignment)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuoteLineInput {
    item_id: Uuid,
    quantity: String,
    unit_price: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuoteDraftInput {
    currency: Option<String>,
    notes: Option<String>,
    lines: Vec<QuoteLineInput>,
}

fn positive_amount(value: &str) -> ApiResult<()> {
    amount(&Some(value.to_owned()))?;
    if value.chars().all(|c| c == '0' || c == '.') {
        return Err(problem(400, "Invalid request").detail("quantity must be greater than zero"));
    }
    Ok(())
}

impl QuoteDraftInput {
    fn validate(&self) -> ApiResult<String> {
        let currency = currency(self.currency.as_deref().unwrap_or("KRW"))?;
        if self.lines.is_empty() || self.lines.len() > 50 {
            return Err(problem(400, "Invalid request").detail("lines must contain 1 to 50 items"));
        }
        opt_text("notes", &self.notes, 2000)?;
        let mut item_ids = HashSet::new();
        for line in &self.lines {
            if !item_ids.insert(line.item_id) {
                return Err(
                    problem(400, "Invalid request").detail("duplicate itemId is not allowed")
                );
            }
            positive_amount(&line.quantity)?;
            amount(&Some(line.unit_price.clone()))?;
        }
        Ok(currency)
    }
}

fn quote_row() -> &'static str {
    "to_jsonb(q) || jsonb_build_object('fx_rate', q.fx_rate::text, 'total_amount_krw', q.total_amount_krw::text) || jsonb_build_object('lines', coalesce((select jsonb_agg(to_jsonb(l) order by l.line_no) from crm.partner_quote_lines l where l.quote_id=q.id), '[]'::jsonb))"
}

fn quote_access(actor: &Actor, opportunity: &Value) -> ApiResult<()> {
    if manager(actor)
        || opportunity.get("owner_id").and_then(Value::as_str) == Some(actor.actor_id.as_str())
    {
        Ok(())
    } else {
        Err(problem(404, "Opportunity not found"))
    }
}

async fn require_active_quote_items(
    a: &App,
    actor: &Actor,
    input: &QuoteDraftInput,
) -> ApiResult<()> {
    let item_ids: Vec<Uuid> = input.lines.iter().map(|line| line.item_id).collect();
    let active_items: i64 = sqlx::query_scalar(
        "select count(distinct item_id) from crm.item_projections where company_code=$1 and item_id=any($2) and status='ACTIVE'",
    )
    .bind(&actor.company_code)
    .bind(&item_ids)
    .fetch_one(&a.pool)
    .await?;
    if active_items != item_ids.len() as i64 {
        return Err(problem(422, "Quote item is unavailable")
            .detail("all items must be active in the MDM projection"));
    }
    Ok(())
}

pub async fn create_quote(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(opportunity_id): axum::extract::Path<Uuid>,
    Body(input): Body<QuoteDraftInput>,
) -> ApiResult<Response> {
    actor.require(QUOTE_WRITERS)?;
    let cur = input.validate()?;
    let opportunity = find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        opportunity_id,
        &actor,
    )
    .await?;
    if opportunity.get("status").and_then(Value::as_str) != Some("OPEN") {
        return Err(problem(
            409,
            "Only open opportunities can receive quote drafts",
        ));
    }
    if !manager(&actor)
        && opportunity.get("owner_id").and_then(Value::as_str) != Some(actor.actor_id.as_str())
    {
        return Err(
            problem(403, "Forbidden").detail("only the opportunity owner can create a quote")
        );
    }
    require_active_quote_items(&a, &actor, &input).await?;
    let quote_id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.partner_quotes(id,company_code,opportunity_id,created_by,currency,notes) values($1,$2,$3,$4,$5,$6)")
        .bind(quote_id).bind(&actor.company_code).bind(opportunity_id).bind(&actor.actor_id).bind(&cur).bind(&input.notes)
        .execute(&mut *tx).await?;
    for (index, line) in input.lines.iter().enumerate() {
        sqlx::query("insert into crm.partner_quote_lines(id,quote_id,line_no,item_id,quantity,unit_price) values($1,$2,$3,$4,$5::numeric,$6::numeric)")
            .bind(new_id()).bind(quote_id).bind(index as i32 + 1).bind(line.item_id).bind(&line.quantity).bind(&line.unit_price)
            .execute(&mut *tx).await?;
    }
    fx::fix_quote(&mut tx, quote_id).await?;
    audit(
        &mut *tx,
        &actor,
        "PARTNER_QUOTE_DRAFT_CREATED",
        "PartnerQuote",
        quote_id,
        None,
    )
    .await?;
    event(
        &mut *tx,
        "com.ax.crm.partner.quote.draft.created.v1",
        json!({
            "quoteId": quote_id, "opportunityId": opportunity_id, "companyCode": actor.company_code,
            "createdBy": actor.actor_id, "currency": cur, "lineCount": input.lines.len(),
        }),
    )
    .await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2",
        quote_row()
    ))
    .bind(quote_id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::CREATED, result)
}

pub async fn list_quotes(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(opportunity_id): axum::extract::Path<Uuid>,
    q: Q,
) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    let opportunity = find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        opportunity_id,
        &actor,
    )
    .await?;
    quote_access(&actor, &opportunity)?;
    let status = status_filter(&q.0, QUOTE_STATUSES)?;
    let order_status = q
        .0
        .get("orderStatus")
        .map(|value| one_of("orderStatus", value, QUOTE_ORDER_STATUSES).map(|_| value.clone()))
        .transpose()?;
    let (page_no, size) = page(&q.0);
    let offset = (page_no - 1) * size;
    let filter = "q.company_code=$1 and q.opportunity_id=$2 and ($3 is null or q.status=$3) and ($4 is null or q.order_status=$4)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select {} from crm.partner_quotes q where {filter} order by q.created_at desc limit $5 offset $6", quote_row()))
        .bind(&actor.company_code).bind(opportunity_id).bind(&status).bind(&order_status).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.partner_quotes q where {filter}"))
        .bind(&actor.company_code).bind(opportunity_id).bind(&status).bind(&order_status).fetch_one(&a.pool).await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page_no, "size": size, "total": total}),
    )
}

pub async fn get_quote(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    let opportunity_id: Uuid = sqlx::query_scalar(
        "select opportunity_id from crm.partner_quotes where id=$1 and company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    let opportunity = find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        opportunity_id,
        &actor,
    )
    .await?;
    quote_access(&actor, &opportunity)?;
    let quote: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2 and q.opportunity_id=$3",
        quote_row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .bind(opportunity_id)
    .fetch_one(&a.pool)
    .await?;
    out(StatusCode::OK, quote)
}

pub async fn quote_history(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    q: Q,
) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    let opportunity_id: Uuid = sqlx::query_scalar(
        "select opportunity_id from crm.partner_quotes where id=$1 and company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    let opportunity = find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        opportunity_id,
        &actor,
    )
    .await?;
    quote_access(&actor, &opportunity)?;
    let action = q
        .0
        .get("action")
        .map(|value| one_of("action", value, QUOTE_HISTORY_ACTIONS).map(|_| value.clone()))
        .transpose()?;
    let (page_no, size) = page(&q.0);
    let offset = (page_no - 1) * size;
    let items: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.audit_logs t where t.company_code=$1 and t.resource='PartnerQuote' and t.resource_id=$2 and ($3 is null or t.action=$3) order by t.created_at desc limit $4 offset $5",
    )
    .bind(&actor.company_code)
    .bind(id.to_string())
    .bind(&action)
    .bind(size)
    .bind(offset)
    .fetch_all(&a.pool)
    .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from crm.audit_logs where company_code=$1 and resource='PartnerQuote' and resource_id=$2 and ($3 is null or action=$3)",
    )
    .bind(&actor.company_code)
    .bind(id.to_string())
    .bind(&action)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page_no, "size": size, "total": total}),
    )
}

pub async fn update_quote(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    Body(input): Body<QuoteDraftInput>,
) -> ApiResult<Response> {
    actor.require(QUOTE_WRITERS)?;
    let cur = input.validate()?;
    let expected = version(&headers)?;
    let (opportunity_id, status, order_status): (Uuid, String, String) = sqlx::query_as(
        "select opportunity_id,status,order_status from crm.partner_quotes where id=$1 and company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    let opportunity = find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        opportunity_id,
        &actor,
    )
    .await?;
    quote_access(&actor, &opportunity)?;
    let editable = matches!(status.as_str(), "DRAFT" | "REJECTED")
        || (status == "APPROVED" && order_status == "REJECTED");
    if !editable {
        return Err(problem(
            409,
            "Only draft, rejected, or ERP-rejected quotes can be updated",
        ));
    }
    require_active_quote_items(&a, &actor, &input).await?;
    let mut tx = a.pool.begin().await?;
    let updated = sqlx::query("update crm.partner_quotes set currency=$4,notes=$5,status='DRAFT',order_status='NOT_REQUESTED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and (status in ('DRAFT','REJECTED') or (status='APPROVED' and order_status='REJECTED'))")
        .bind(id).bind(&actor.company_code).bind(expected).bind(&cur).bind(&input.notes)
        .execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Quote")?;
    sqlx::query("delete from crm.partner_quote_lines where quote_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (index, line) in input.lines.iter().enumerate() {
        sqlx::query("insert into crm.partner_quote_lines(id,quote_id,line_no,item_id,quantity,unit_price) values($1,$2,$3,$4,$5::numeric,$6::numeric)")
            .bind(new_id()).bind(id).bind(index as i32 + 1).bind(line.item_id).bind(&line.quantity).bind(&line.unit_price)
            .execute(&mut *tx).await?;
    }
    fx::fix_quote(&mut tx, id).await?;
    audit(
        &mut *tx,
        &actor,
        "PARTNER_QUOTE_DRAFT_UPDATED",
        "PartnerQuote",
        id,
        None,
    )
    .await?;
    event(
        &mut *tx,
        "com.ax.crm.partner.quote.draft.updated.v1",
        json!({
            "quoteId": id, "opportunityId": opportunity_id, "companyCode": actor.company_code,
            "updatedBy": actor.actor_id, "currency": cur, "lineCount": input.lines.len(),
        }),
    )
    .await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2",
        quote_row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, result)
}

pub async fn submit_quote(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
) -> ApiResult<Response> {
    actor.require(QUOTE_WRITERS)?;
    let expected = version(&headers)?;
    let current: (Uuid, String, String, String) = sqlx::query_as(
        "select q.opportunity_id,q.status,q.created_by,o.owner_id from crm.partner_quotes q join crm.opportunities o on o.id=q.opportunity_id where q.id=$1 and q.company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        current.0,
        &actor,
    )
    .await?;
    if !manager(&actor) && current.3 != actor.actor_id {
        return Err(
            problem(403, "Forbidden").detail("only the opportunity owner can submit a quote")
        );
    }
    if current.1 != "DRAFT" {
        return Err(problem(409, "Only draft quotes can be submitted"));
    }
    let mut tx = a.pool.begin().await?;
    let updated = sqlx::query("update crm.partner_quotes set status='SUBMITTED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and status='DRAFT'")
        .bind(id).bind(&actor.company_code).bind(expected).execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Quote")?;
    audit(
        &mut *tx,
        &actor,
        "PARTNER_QUOTE_SUBMITTED",
        "PartnerQuote",
        id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.partner.quote.submitted.v1", json!({
        "quoteId": id, "opportunityId": current.0, "companyCode": actor.company_code, "submittedBy": actor.actor_id,
    })).await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2",
        quote_row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuoteReview {
    decision: String,
    reason: Option<String>,
}

impl QuoteReview {
    fn validate(&self) -> ApiResult<()> {
        one_of("decision", &self.decision, QUOTE_DECISIONS)?;
        opt_text("reason", &self.reason, 1000)?;
        if self.decision == "REJECT" && self.reason.as_deref().is_none_or(|v| v.trim().is_empty()) {
            return Err(problem(400, "Invalid request").detail("reason is required when rejecting"));
        }
        Ok(())
    }
}

pub async fn review_quote(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    Body(input): Body<QuoteReview>,
) -> ApiResult<Response> {
    actor.require(QUOTE_REVIEWERS)?;
    input.validate()?;
    let expected = version(&headers)?;
    let current: (Uuid, String) = sqlx::query_as(
        "select opportunity_id,status from crm.partner_quotes where id=$1 and company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        current.0,
        &actor,
    )
    .await?;
    if current.1 != "SUBMITTED" {
        return Err(problem(409, "Only submitted quotes can be reviewed"));
    }
    let status = if input.decision == "APPROVE" {
        "APPROVED"
    } else {
        "REJECTED"
    };
    let mut tx = a.pool.begin().await?;
    let updated = sqlx::query("update crm.partner_quotes set status=$4,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3 and status='SUBMITTED'")
        .bind(id).bind(&actor.company_code).bind(expected).bind(status).execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Quote")?;
    audit(
        &mut *tx,
        &actor,
        &format!("PARTNER_QUOTE_{status}"),
        "PartnerQuote",
        id,
        input.reason.as_deref(),
    )
    .await?;
    event(&mut *tx, &format!("com.ax.crm.partner.quote.{}.v1", status.to_ascii_lowercase()), json!({
        "quoteId": id, "opportunityId": current.0, "companyCode": actor.company_code, "reviewedBy": actor.actor_id,
        "reason": input.reason,
    })).await?;
    let result: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2",
        quote_row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuoteHandoffInput {
    note: Option<String>,
}

pub async fn request_quote_handoff(
    State(a): State<App>,
    actor: Actor,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    Body(input): Body<QuoteHandoffInput>,
) -> ApiResult<Response> {
    actor.require(QUOTE_REVIEWERS)?;
    opt_text("note", &input.note, 500)?;
    let expected = version(&headers)?;
    let current: (Uuid, String, String, Option<Uuid>, String) = sqlx::query_as(
        "select q.opportunity_id,q.status,o.stage::text,o.erp_customer_id,o.handoff_status::text from crm.partner_quotes q join crm.opportunities o on o.id=q.opportunity_id where q.id=$1 and q.company_code=$2",
    )
    .bind(id)
    .bind(&actor.company_code)
    .fetch_optional(&a.pool)
    .await?
    .ok_or_else(|| problem(404, "Quote not found"))?;
    find_scoped(
        &a.pool,
        "to_jsonb(t)",
        "opportunities",
        "Opportunity",
        current.0,
        &actor,
    )
    .await?;
    if current.1 != "APPROVED" {
        return Err(problem(409, "Only approved quotes can request ERP handoff"));
    }
    let customer = current.3.map(|value| value.to_string());
    if let Some(reason) =
        policy::assert_handoff(current.2.as_str(), customer.as_deref(), current.4.as_str())
    {
        return Err(problem(409, "ERP Handoff blocked").detail(reason));
    }
    let handoff_id = new_id();
    let correlation = new_id();
    let mut tx = a.pool.begin().await?;
    let updated = sqlx::query("update crm.opportunities set handoff_status='PENDING',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(current.0).bind(&actor.company_code).bind(expected).execute(&mut *tx).await?;
    conflict(updated.rows_affected(), "Opportunity")?;
    let quote_updated = sqlx::query("update crm.partner_quotes set order_status='PENDING',order_rejection_code=null,order_rejection_reason=null,version=version+1,order_updated_at=now(),updated_at=now() where id=$1 and company_code=$2 and status='APPROVED' and order_status='NOT_REQUESTED'")
        .bind(id).bind(&actor.company_code).execute(&mut *tx).await?;
    conflict(quote_updated.rows_affected(), "Quote")?;
    sqlx::query("insert into crm.external_handoffs(id,company_code,opportunity_id,quote_id,handoff_type,correlation_id) values($1,$2,$3,$4,'SALES_ORDER'::crm.\"HandoffType\",$5)")
        .bind(handoff_id).bind(&actor.company_code).bind(current.0).bind(id).bind(correlation).execute(&mut *tx).await?;
    audit(
        &mut *tx,
        &actor,
        "ERP_HANDOFF_REQUESTED_FROM_QUOTE",
        "PartnerQuote",
        id,
        input.note.as_deref(),
    )
    .await?;
    let handoff = find(
        &mut *tx,
        "to_jsonb(t)",
        "external_handoffs",
        "Handoff",
        handoff_id,
        &actor.company_code,
    )
    .await?;
    let quote_snapshot: Value = sqlx::query_scalar(&format!(
        "select {} from crm.partner_quotes q where q.id=$1 and q.company_code=$2",
        quote_row()
    ))
    .bind(id)
    .bind(&actor.company_code)
    .fetch_one(&mut *tx)
    .await?;
    event(&mut *tx, "com.ax.crm.erp-handoff.requested.v1", json!({
        "handoffId": handoff_id, "correlationId": correlation, "quoteId": id, "opportunityId": current.0,
        "erpCustomerId": current.3, "handoffType": "SALES_ORDER", "requestedAt": handoff.get("requested_at"),
        "companyCode": actor.company_code, "quoteSnapshot": quote_snapshot,
    })).await?;
    tx.commit().await?;
    out(StatusCode::ACCEPTED, handoff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_defaults_currency_and_requires_prospect() {
        let input = DealRegistrationInput {
            erp_customer_id: None,
            prospect_name: "Acme".into(),
            product_id: None,
            territory_code: None,
            sales_org_code: Some("KR01".into()),
            business_unit_code: None,
            expected_amount: None,
            currency: None,
            expected_close_date: None,
        };
        assert_eq!(input.validate().unwrap(), "KRW");
    }

    fn actor(id: &str, roles: &[&str], orgs: &[&str]) -> Actor {
        Actor {
            actor_id: id.into(),
            company_code: "1000".into(),
            roles: roles.iter().map(|r| r.to_string()).collect(),
            sales_org_codes: orgs.iter().map(|r| r.to_string()).collect(),
            business_unit_codes: vec![],
            trace_id: None,
        }
    }

    #[test]
    fn deal_review_requires_manager_data_scope() {
        let kr01_manager = actor("m1", &["crm:sales-manager"], &["KR01"]);
        assert!(can_review_deal(&kr01_manager, Some("KR01"), None));
        assert!(!can_review_deal(&kr01_manager, Some("KR02"), None));
        let unscoped_manager = actor("m2", &["crm:sales-manager"], &[]);
        assert!(!can_review_deal(&unscoped_manager, Some("KR01"), None));
        let admin = actor("a1", &["crm:admin"], &[]);
        assert!(can_review_deal(&admin, Some("KR02"), None));
        let scoped_partner = actor("p2", &["crm:partner-sales"], &["KR02"]);
        assert!(!can_review_deal(&scoped_partner, Some("KR02"), None));
    }

    #[test]
    fn review_requires_protection_or_reason() {
        assert!(DealReview {
            decision: "APPROVE".into(),
            reason: None,
            protection_until: None
        }
        .validate()
        .is_err());
        assert!(DealReview {
            decision: "REJECT".into(),
            reason: None,
            protection_until: None
        }
        .validate()
        .is_err());
        assert!(DealReview {
            decision: "REJECT".into(),
            reason: Some("duplicate".into()),
            protection_until: None
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn lead_assignment_requires_future_acceptance() {
        assert!(LeadAssignmentInput {
            assignee_id: "partner-1".into(),
            accept_by: Utc::now()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn quote_draft_requires_lines_and_valid_amounts() {
        assert!(QuoteDraftInput {
            currency: None,
            notes: None,
            lines: vec![]
        }
        .validate()
        .is_err());
        assert!(QuoteDraftInput {
            currency: Some("KRW".into()),
            notes: None,
            lines: vec![QuoteLineInput {
                item_id: new_id(),
                quantity: "1".into(),
                unit_price: "1000".into()
            }],
        }
        .validate()
        .is_ok());
        assert!(QuoteDraftInput {
            currency: None,
            notes: None,
            lines: vec![QuoteLineInput {
                item_id: new_id(),
                quantity: "0.0000".into(),
                unit_price: "0".into()
            }],
        }
        .validate()
        .is_err());
    }

    #[test]
    fn quote_review_requires_reason_on_rejection() {
        assert!(QuoteReview {
            decision: "REJECT".into(),
            reason: None
        }
        .validate()
        .is_err());
        assert!(QuoteReview {
            decision: "APPROVE".into(),
            reason: None
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn quote_draft_rejects_duplicate_items() {
        let item_id = new_id();
        assert!(QuoteDraftInput {
            currency: None,
            notes: None,
            lines: vec![
                QuoteLineInput {
                    item_id,
                    quantity: "1".into(),
                    unit_price: "100".into()
                },
                QuoteLineInput {
                    item_id,
                    quantity: "2".into(),
                    unit_price: "200".into()
                },
            ],
        }
        .validate()
        .is_err());
    }
}
