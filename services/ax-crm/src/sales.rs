// Lead·Contact·Opportunity·Interaction·Customer 360 영업 API (Lead-to-Order 수직기능).
use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{
        amount, audit, camel, currency, email, event, iso_date, new_id, one_of, opt_text, text,
        version, OPP_ROW, ROW,
    },
    fx, policy,
    problem::{problem, ApiResult, Body},
    App,
};

pub const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager"];
pub const SALES_MANAGER: &[&str] = &["crm:sales-manager"];
pub const CONTACT_WRITERS: &[&str] = &[
    "crm:sales-representative",
    "crm:sales-manager",
    "crm:service-agent",
    "crm:service-manager",
];

pub type Q = Query<HashMap<String, String>>;

pub fn out(status: StatusCode, value: Value) -> ApiResult<Response> {
    Ok((status, Json(camel(value))).into_response())
}

pub fn page(q: &HashMap<String, String>) -> (i64, i64) {
    let int = |k: &str, d: i64| {
        q.get(k)
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(d)
    };
    (int("page", 1).min(100_000), int("size", 50).min(100))
}

/// 멀티 파이프라인 정의(단계 라벨 포함)를 반환한다.
pub async fn list_pipelines(actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    out(StatusCode::OK, json!({ "items": policy::pipeline_metadata() }))
}

/// 범위가 적용된 Opportunity 단계별 파이프라인 요약을 제공한다. CRM 원장만 집계하며 ERP 실적은 포함하지 않는다.
pub async fn pipeline_dashboard(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let pipeline_type = q
        .get("pipelineType")
        .filter(|v| !v.is_empty())
        .map(|v| {
            one_of("pipelineType", v, policy::PIPELINES)?;
            Ok::<_, crate::problem::Problem>(v.clone())
        })
        .transpose()?;
    let scope = r#"t.company_code=$1
        and (
            $2
            or (
                cardinality($3::text[]) > 0
                and (
                    t.sales_org_code = any($3)
                    or t.business_unit_code = any($4)
                    or exists (
                        select 1
                        from crm.account_hierarchy h
                        where h.company_code=t.company_code
                          and h.erp_customer_id=t.erp_customer_id
                          and (h.sales_org_code = any($3) or h.business_unit_code = any($4))
                    )
                )
            )
        )"#;
    let items: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('stage', t.stage::text, 'status', t.status::text, 'opportunityCount', count(*), 'expectedAmount', coalesce(sum(t.expected_amount), 0)::text, 'weightedAmount', coalesce(sum(t.expected_amount * t.probability::numeric / 100), 0)::text) from crm.opportunities t where {scope} and ($5::text is null or t.pipeline_type=$5) group by t.stage,t.status order by t.stage,t.status"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&pipeline_type)
    .fetch_all(&a.pool)
    .await?;
    let by_pipeline: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('pipelineType', t.pipeline_type, 'opportunityCount', count(*), 'openCount', count(*) filter (where t.status='OPEN'), 'wonCount', count(*) filter (where t.status='WON'), 'expectedAmount', coalesce(sum(t.expected_amount), 0)::text, 'weightedAmount', coalesce(sum(t.expected_amount * t.probability::numeric / 100), 0)::text) from crm.opportunities t where {scope} group by t.pipeline_type order by t.pipeline_type"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_all(&a.pool)
    .await?;
    let total: Value = sqlx::query_scalar(&format!(
        "select jsonb_build_object('opportunityCount', count(*), 'expectedAmount', coalesce(sum(t.expected_amount), 0)::text, 'weightedAmount', coalesce(sum(t.expected_amount * t.probability::numeric / 100), 0)::text) from crm.opportunities t where {scope} and ($5::text is null or t.pipeline_type=$5)"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&pipeline_type)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": items, "byPipeline": by_pipeline, "total": total }),
    )
}

pub fn status_filter(q: &HashMap<String, String>, allowed: &[&str]) -> ApiResult<Option<String>> {
    q.get("status")
        .map(|s| one_of("status", s, allowed).map(|_| s.clone()))
        .transpose()
}

pub fn uuid_filter(q: &HashMap<String, String>, key: &str) -> ApiResult<Option<Uuid>> {
    q.get(key)
        .map(|v| {
            Uuid::parse_str(v).map_err(|_| {
                problem(400, "Invalid request").detail(format!("{key} must be a UUID"))
            })
        })
        .transpose()
}

/// 회사 경계 안의 단건 조회. 없으면 404.
pub async fn find(
    ex: impl PgExecutor<'_>,
    expr: &str,
    table: &str,
    label: &str,
    id: Uuid,
    company: &str,
) -> ApiResult<Value> {
    sqlx::query_scalar::<_, Value>(&format!(
        "select {expr} from crm.{table} t where id=$1 and company_code=$2"
    ))
    .bind(id)
    .bind(company)
    .fetch_optional(ex)
    .await?
    .ok_or_else(|| problem(404, format!("{label} not found")))
}

/// 회사 경계와 JWT 데이터 범위를 함께 적용하는 영업 데이터 단건 조회.
pub async fn find_scoped(
    ex: impl PgExecutor<'_>,
    expr: &str,
    table: &str,
    label: &str,
    id: Uuid,
    actor: &Actor,
) -> ApiResult<Value> {
    sqlx::query_scalar::<_, Value>(&format!(
        "select {expr} from crm.{table} t where t.id=$1 and t.company_code=$2 and ($3 or (cardinality($4::text[]) > 0 and (t.sales_org_code = any($4) or t.business_unit_code = any($5))))"
    ))
    .bind(id)
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_optional(ex)
    .await?
    .ok_or_else(|| problem(404, format!("{label} not found")))
}

/// 거래처 ID를 소유한 Service·Claim 데이터의 회사·범위 경계를 함께 적용한다.
pub async fn find_customer_scoped(
    ex: impl PgExecutor<'_>,
    expr: &str,
    table: &str,
    label: &str,
    id: Uuid,
    actor: &Actor,
) -> ApiResult<Value> {
    sqlx::query_scalar::<_, Value>(&format!(
        "select {expr} from crm.{table} t where t.id=$1 and t.company_code=$2 and ($3 or exists (select 1 from crm.account_hierarchy h where h.company_code=t.company_code and h.erp_customer_id=t.erp_customer_id and (h.sales_org_code = any($4) or h.business_unit_code = any($5))))"
    ))
    .bind(id)
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_optional(ex)
    .await?
    .ok_or_else(|| problem(404, format!("{label} not found")))
}

pub async fn require_customer_scope(
    ex: impl PgExecutor<'_>,
    actor: &Actor,
    customer: Uuid,
) -> ApiResult<()> {
    if actor.unrestricted_scope() {
        return Ok(());
    }
    let allowed: bool = sqlx::query_scalar("select exists (select 1 from crm.account_hierarchy h where h.company_code=$1 and h.erp_customer_id=$2 and (h.sales_org_code = any($3) or h.business_unit_code = any($4)))")
        .bind(&actor.company_code).bind(customer).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).fetch_one(ex).await?;
    if allowed {
        Ok(())
    } else {
        Err(problem(404, "Customer not found"))
    }
}

fn require_scope(
    actor: &Actor,
    sales_org_code: Option<&str>,
    business_unit_code: Option<&str>,
) -> ApiResult<()> {
    if actor.has_data_scope(sales_org_code, business_unit_code) {
        Ok(())
    } else {
        Err(problem(403, "Forbidden").detail("sales or business data scope is required"))
    }
}

pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn conflict(affected: u64, label: &str) -> ApiResult<()> {
    if affected == 1 {
        Ok(())
    } else {
        Err(problem(409, format!("{label} version conflict")))
    }
}

const LEAD_STATUS: &[&str] = &[
    "NEW",
    "QUALIFYING",
    "QUALIFIED",
    "CONVERTED",
    "DISQUALIFIED",
];
const OPP_STATUS: &[&str] = &["OPEN", "WON", "LOST"];

// ---------- Lead ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadInput {
    prospect_name: Option<String>,
    contact_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    source: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

impl LeadInput {
    fn check(&self, create: bool) -> ApiResult<()> {
        match (&self.prospect_name, create) {
            (Some(n), _) => text("prospectName", n, 1, 200)?,
            (None, true) => text("prospectName", "", 1, 200)?,
            _ => {}
        }
        opt_text("contactName", &self.contact_name, 100)?;
        email(&self.email)?;
        opt_text("phone", &self.phone, 50)?;
        opt_text("source", &self.source, 50)
            .and_then(|_| opt_text("salesOrgCode", &self.sales_org_code, 32))
            .and_then(|_| opt_text("businessUnitCode", &self.business_unit_code, 32))
    }
}

pub async fn list_leads(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, LEAD_STATUS)?;
    let (page, size) = page(&q);
    let scope = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4))))";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(t) from crm.leads t where {scope} and ($5::text is null or status::text=$5) order by created_at desc limit $6 offset $7"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(size).bind((page - 1) * size).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.leads t where {scope} and ($5::text is null or status::text=$5)"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(items)), "page": page, "size": size, "total": total }),
    )
}

pub async fn get_lead(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.read()?;
    out(
        StatusCode::OK,
        find_scoped(&a.pool, ROW, "leads", "Lead", id, &actor).await?,
    )
}

pub async fn create_lead(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<LeadInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    d.check(true)?;
    require_scope(
        &actor,
        d.sales_org_code.as_deref(),
        d.business_unit_code.as_deref(),
    )?;
    let id = new_id();
    let duplicate: Option<Uuid> = sqlx::query_scalar("select id from crm.leads where company_code=$1 and status in ('NEW','QUALIFYING','QUALIFIED') and (lower(prospect_name)=lower($2) or ($3::text is not null and lower(email)=lower($3))) limit 1")
        .bind(&actor.company_code).bind(&d.prospect_name).bind(&d.email).fetch_optional(&a.pool).await?;
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.leads(id,company_code,prospect_name,contact_name,email,phone,source,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(&actor.company_code).bind(&d.prospect_name).bind(&d.contact_name).bind(&d.email).bind(&d.phone).bind(&d.source).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    audit(&mut *tx, &actor, "LEAD_CREATED", "Lead", id, None).await?;
    if let (Some(dup), true) = (duplicate, a.cfg.ai_mock) {
        insight(
            &mut *tx,
            &actor.company_code,
            "DUPLICATE_LEAD",
            "Lead",
            id,
            json!([{ "leadId": dup }]),
            &format!("기존 Lead {dup}와 중복 가능성이 있습니다."),
            "0.8",
        )
        .await?;
    }
    let row = find(&mut *tx, ROW, "leads", "Lead", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn update_lead(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<LeadInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    d.check(false)?;
    let current = find_scoped(&a.pool, ROW, "leads", "Lead", id, &actor).await?;
    let v = version(&h)?;
    require_scope(
        &actor,
        d.sales_org_code
            .as_deref()
            .or_else(|| current.get("sales_org_code").and_then(Value::as_str)),
        d.business_unit_code
            .as_deref()
            .or_else(|| current.get("business_unit_code").and_then(Value::as_str)),
    )?;
    if matches!(s(&current, "status"), "CONVERTED" | "DISQUALIFIED") {
        return Err(problem(409, "Terminal Lead is immutable"));
    }
    let r = sqlx::query("update crm.leads set prospect_name=coalesce($4,prospect_name),contact_name=coalesce($5,contact_name),email=coalesce($6,email),phone=coalesce($7,phone),source=coalesce($8,source),sales_org_code=coalesce($9,sales_org_code),business_unit_code=coalesce($10,business_unit_code),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.prospect_name).bind(&d.contact_name).bind(&d.email).bind(&d.phone).bind(&d.source).bind(&d.sales_org_code).bind(&d.business_unit_code)
        .execute(&a.pool).await?;
    conflict(r.rows_affected(), "Lead")?;
    audit(&a.pool, &actor, "LEAD_UPDATED", "Lead", id, None).await?;
    out(
        StatusCode::OK,
        find(&a.pool, ROW, "leads", "Lead", id, &actor.company_code).await?,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Qualify {
    decision: String,
    reason: Option<String>,
}

pub async fn qualify_lead(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<Qualify>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    one_of("decision", &d.decision, &["START", "QUALIFY", "DISQUALIFY"])?;
    opt_text("reason", &d.reason, 500)?;
    let current = find_scoped(&a.pool, ROW, "leads", "Lead", id, &actor).await?;
    let v = version(&h)?;
    let next = match d.decision.as_str() {
        "START" => "QUALIFYING",
        "QUALIFY" => "QUALIFIED",
        _ => "DISQUALIFIED",
    };
    let from = s(&current, "status");
    if !policy::can_transition(policy::LEAD, from, next) {
        return Err(problem(409, "Invalid Lead transition").detail(format!("{from} -> {next}")));
    }
    if next == "DISQUALIFIED" && d.reason.as_deref().is_none_or(str::is_empty) {
        return Err(problem(400, "Disqualification reason required"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.leads set status=$4::crm.\"LeadStatus\",disqualify_reason=$5,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(next).bind(if next == "DISQUALIFIED" { d.reason.as_deref() } else { None })
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Lead")?;
    audit(
        &mut *tx,
        &actor,
        &format!("LEAD_{next}"),
        "Lead",
        id,
        d.reason.as_deref(),
    )
    .await?;
    if next == "QUALIFIED" {
        event(&mut *tx, "com.ax.crm.lead.qualified.v1", json!({ "leadId": id, "prospectName": s(&current, "prospect_name"), "qualifiedAt": chrono::Utc::now(), "companyCode": actor.company_code })).await?;
    }
    let row = find(&mut *tx, ROW, "leads", "Lead", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Convert {
    erp_customer_id: Option<Uuid>,
    opportunity_name: String,
    expected_amount: Option<String>,
    currency: String,
    expected_close_date: Option<String>,
    pipeline_type: Option<String>,
}

pub async fn convert_lead(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<Convert>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    text("opportunityName", &d.opportunity_name, 1, 200)?;
    amount(&d.expected_amount)?;
    let cur = currency(&d.currency)?;
    if let Some(date) = &d.expected_close_date {
        iso_date("expectedCloseDate", date)?;
    }
    let pipeline_type = d.pipeline_type.as_deref().unwrap_or("STANDARD");
    one_of("pipelineType", pipeline_type, policy::PIPELINES)?;
    let lead = find_scoped(&a.pool, ROW, "leads", "Lead", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::LEAD, s(&lead, "status"), "CONVERTED") {
        return Err(problem(409, "Only QUALIFIED Lead can be converted"));
    }
    let (contact_id, opp_id) = (new_id(), new_id());
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.leads set status='CONVERTED',converted_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Lead")?;
    let full_name = lead
        .get("contact_name")
        .and_then(Value::as_str)
        .unwrap_or(s(&lead, "prospect_name"));
    sqlx::query("insert into crm.contacts(id,company_code,source_lead_id,erp_customer_id,full_name,email,phone,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(contact_id).bind(&actor.company_code).bind(id).bind(d.erp_customer_id).bind(full_name)
        .bind(lead.get("email").and_then(Value::as_str)).bind(lead.get("phone").and_then(Value::as_str))
        .bind(lead.get("sales_org_code").and_then(Value::as_str)).bind(lead.get("business_unit_code").and_then(Value::as_str)).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    sqlx::query("insert into crm.opportunities(id,company_code,source_lead_id,contact_id,erp_customer_id,name,expected_amount,currency,expected_close_date,pipeline_type,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,$6,coalesce($7::numeric,0),$8,$9::date,$10,$11,$12,$13)")
        .bind(opp_id).bind(&actor.company_code).bind(id).bind(contact_id).bind(d.erp_customer_id).bind(&d.opportunity_name).bind(&d.expected_amount).bind(&cur).bind(&d.expected_close_date).bind(pipeline_type)
        .bind(lead.get("sales_org_code").and_then(Value::as_str)).bind(lead.get("business_unit_code").and_then(Value::as_str)).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    fx::fix_opportunity(&mut tx, opp_id).await?;
    audit(&mut *tx, &actor, "LEAD_CONVERTED", "Lead", id, None).await?;
    let result = json!({
        "lead": camel(find(&mut *tx, ROW, "leads", "Lead", id, &actor.company_code).await?),
        "contact": camel(find(&mut *tx, ROW, "contacts", "Contact", contact_id, &actor.company_code).await?),
        "opportunity": camel(find(&mut *tx, OPP_ROW, "opportunities", "Opportunity", opp_id, &actor.company_code).await?),
    });
    tx.commit().await?;
    Ok((StatusCode::OK, Json(result)).into_response())
}

// ---------- Contact ----------

const CHANNELS: &[&str] = &["EMAIL", "PHONE", "NONE"];
const CONSENTS: &[&str] = &["UNKNOWN", "GRANTED", "WITHDRAWN"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactInput {
    erp_customer_id: Option<Uuid>,
    full_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    preferred_channel: Option<String>,
    consent_status: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

impl ContactInput {
    fn check(&self, create: bool) -> ApiResult<()> {
        match (&self.full_name, create) {
            (Some(n), _) => text("fullName", n, 1, 100)?,
            (None, true) => text("fullName", "", 1, 100)?,
            _ => {}
        }
        email(&self.email)?;
        opt_text("phone", &self.phone, 50)?;
        if let Some(c) = &self.preferred_channel {
            one_of("preferredChannel", c, CHANNELS)?;
        }
        if let Some(c) = &self.consent_status {
            one_of("consentStatus", c, CONSENTS)?;
        }
        opt_text("salesOrgCode", &self.sales_org_code, 32)?;
        opt_text("businessUnitCode", &self.business_unit_code, 32)?;
        Ok(())
    }
}

pub async fn list_contacts(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let term = search(&q)?;
    let consent_status = q
        .get("consentStatus")
        .map(|value| one_of("consentStatus", value, CONSENTS).map(|_| value.clone()))
        .transpose()?;
    let preferred_channel = q
        .get("preferredChannel")
        .map(|value| one_of("preferredChannel", value, CHANNELS).map(|_| value.clone()))
        .transpose()?;
    let (page, size) = page(&q);
    let scope = "company_code=$1 and ($2::text is null or position($2 in lower(coalesce(full_name,''))) > 0 or position($2 in lower(coalesce(email,''))) > 0) and ($3 or (cardinality($4::text[]) > 0 and (sales_org_code = any($4) or business_unit_code = any($5)))) and ($6::uuid is null or erp_customer_id=$6) and ($7::text is null or consent_status::text=$7) and ($8::text is null or preferred_channel::text=$8)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(t) from crm.contacts t where {scope} order by full_name limit $9 offset $10"))
        .bind(&actor.company_code).bind(&term).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer).bind(&consent_status).bind(&preferred_channel).bind(size).bind((page - 1) * size).fetch_all(&a.pool).await?;
    let total: i64 =
        sqlx::query_scalar(&format!("select count(*) from crm.contacts where {scope}"))
            .bind(&actor.company_code)
            .bind(&term)
            .bind(actor.unrestricted_scope())
            .bind(&actor.sales_org_codes)
            .bind(&actor.business_unit_codes)
            .bind(customer)
            .bind(&consent_status)
            .bind(&preferred_channel)
            .fetch_one(&a.pool)
            .await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page, "size": size, "total": total}),
    )
}

pub async fn get_contact(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.read()?;
    out(
        StatusCode::OK,
        find_scoped(&a.pool, ROW, "contacts", "Contact", id, &actor).await?,
    )
}

pub async fn create_contact(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<ContactInput>,
) -> ApiResult<Response> {
    actor.require(CONTACT_WRITERS)?;
    d.check(true)?;
    require_scope(
        &actor,
        d.sales_org_code.as_deref(),
        d.business_unit_code.as_deref(),
    )?;
    let id = new_id();
    sqlx::query("insert into crm.contacts(id,company_code,erp_customer_id,full_name,email,phone,preferred_channel,consent_status,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,$6,coalesce($7,'NONE')::crm.\"PreferredChannel\",coalesce($8,'UNKNOWN')::crm.\"ConsentStatus\",$9,$10,$11)")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(&d.full_name).bind(&d.email).bind(&d.phone).bind(&d.preferred_channel).bind(&d.consent_status).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&actor.actor_id)
        .execute(&a.pool).await?;
    audit(&a.pool, &actor, "CONTACT_CREATED", "Contact", id, None).await?;
    out(
        StatusCode::CREATED,
        find_scoped(&a.pool, ROW, "contacts", "Contact", id, &actor).await?,
    )
}

pub async fn update_contact(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<ContactInput>,
) -> ApiResult<Response> {
    actor.require(CONTACT_WRITERS)?;
    d.check(false)?;
    let current = find_scoped(&a.pool, ROW, "contacts", "Contact", id, &actor).await?;
    require_scope(
        &actor,
        d.sales_org_code
            .as_deref()
            .or_else(|| current.get("sales_org_code").and_then(Value::as_str)),
        d.business_unit_code
            .as_deref()
            .or_else(|| current.get("business_unit_code").and_then(Value::as_str)),
    )?;
    let v = version(&h)?;
    let r = sqlx::query("update crm.contacts set erp_customer_id=coalesce($4,erp_customer_id),full_name=coalesce($5,full_name),email=coalesce($6,email),phone=coalesce($7,phone),preferred_channel=coalesce($8::crm.\"PreferredChannel\",preferred_channel),consent_status=coalesce($9::crm.\"ConsentStatus\",consent_status),sales_org_code=coalesce($10,sales_org_code),business_unit_code=coalesce($11,business_unit_code),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(d.erp_customer_id).bind(&d.full_name).bind(&d.email).bind(&d.phone).bind(&d.preferred_channel).bind(&d.consent_status).bind(&d.sales_org_code).bind(&d.business_unit_code)
        .execute(&a.pool).await?;
    conflict(r.rows_affected(), "Contact")?;
    audit(&a.pool, &actor, "CONTACT_UPDATED", "Contact", id, None).await?;
    out(
        StatusCode::OK,
        find_scoped(&a.pool, ROW, "contacts", "Contact", id, &actor).await?,
    )
}

// ---------- Opportunity ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OppInput {
    erp_customer_id: Option<Uuid>,
    contact_id: Option<Uuid>,
    name: Option<String>,
    expected_amount: Option<String>,
    currency: Option<String>,
    probability: Option<i32>,
    expected_close_date: Option<String>,
    pipeline_type: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

impl OppInput {
    fn check(&self, create: bool) -> ApiResult<Option<String>> {
        match (&self.name, create) {
            (Some(n), _) => text("name", n, 1, 200)?,
            (None, true) => text("name", "", 1, 200)?,
            _ => {}
        }
        amount(&self.expected_amount)?;
        if let Some(p) = &self.pipeline_type {
            one_of("pipelineType", p, policy::PIPELINES)?;
        }
        if create && self.probability.is_some() {
            return Err(
                problem(400, "Invalid request").detail("property probability should not exist")
            );
        }
        if self.probability.is_some_and(|p| !(0..=100).contains(&p)) {
            return Err(problem(400, "Invalid request").detail("probability must be 0..100"));
        }
        if let Some(d) = &self.expected_close_date {
            iso_date("expectedCloseDate", d)?;
        }
        match (&self.currency, create) {
            (Some(c), _) => currency(c).map(Some),
            (None, true) => currency("").map(Some),
            (None, false) => Ok(None),
        }
        .and_then(|result| {
            opt_text("salesOrgCode", &self.sales_org_code, 32)?;
            opt_text("businessUnitCode", &self.business_unit_code, 32)?;
            Ok(result)
        })
    }
}

pub async fn list_opportunities(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, OPP_STATUS)?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let pipeline_type = q
        .get("pipelineType")
        .filter(|v| !v.is_empty())
        .map(|v| {
            one_of("pipelineType", v, policy::PIPELINES)?;
            Ok::<_, crate::problem::Problem>(v.clone())
        })
        .transpose()?;
    let (page, size) = page(&q);
    let filter = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4)))) and ($5::text is null or status::text=$5) and ($6::uuid is null or erp_customer_id=$6) and ($7::text is null or pipeline_type=$7)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select {OPP_ROW} from crm.opportunities t where {filter} order by updated_at desc limit $8 offset $9"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(customer).bind(&pipeline_type).bind(size).bind((page - 1) * size).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.opportunities t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .bind(customer)
    .bind(&pipeline_type)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(items)), "page": page, "size": size, "total": total }),
    )
}

pub async fn get_opportunity(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.read()?;
    out(
        StatusCode::OK,
        find_scoped(&a.pool, OPP_ROW, "opportunities", "Opportunity", id, &actor).await?,
    )
}

pub async fn create_opportunity(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<OppInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let cur = d.check(true)?;
    require_scope(
        &actor,
        d.sales_org_code.as_deref(),
        d.business_unit_code.as_deref(),
    )?;
    if let Some(c) = d.contact_id {
        find_scoped(&a.pool, ROW, "contacts", "Contact", c, &actor).await?;
    }
    let id = new_id();
    let pipeline_type = d.pipeline_type.as_deref().unwrap_or("STANDARD");
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.opportunities(id,company_code,erp_customer_id,contact_id,name,expected_amount,currency,expected_close_date,pipeline_type,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,coalesce($6::numeric,0),$7,$8::date,$9,$10,$11,$12)")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(d.contact_id).bind(&d.name).bind(&d.expected_amount).bind(&cur).bind(&d.expected_close_date).bind(pipeline_type).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    fx::fix_opportunity(&mut tx, id).await?;
    audit(
        &mut *tx,
        &actor,
        "OPPORTUNITY_CREATED",
        "Opportunity",
        id,
        None,
    )
    .await?;
    tx.commit().await?;
    out(
        StatusCode::CREATED,
        find_scoped(&a.pool, OPP_ROW, "opportunities", "Opportunity", id, &actor).await?,
    )
}

pub async fn update_opportunity(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<OppInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let cur = d.check(false)?;
    let current = find_scoped(&a.pool, OPP_ROW, "opportunities", "Opportunity", id, &actor).await?;
    let v = version(&h)?;
    require_scope(
        &actor,
        d.sales_org_code
            .as_deref()
            .or_else(|| current.get("sales_org_code").and_then(Value::as_str)),
        d.business_unit_code
            .as_deref()
            .or_else(|| current.get("business_unit_code").and_then(Value::as_str)),
    )?;
    if s(&current, "status") != "OPEN" {
        return Err(problem(409, "Closed Opportunity is immutable"));
    }
    if let Some(c) = d.contact_id {
        find_scoped(&a.pool, ROW, "contacts", "Contact", c, &actor).await?;
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.opportunities set erp_customer_id=coalesce($4,erp_customer_id),contact_id=coalesce($5,contact_id),name=coalesce($6,name),expected_amount=coalesce($7::numeric,expected_amount),currency=coalesce($8,currency),probability=coalesce($9,probability),expected_close_date=coalesce($10::date,expected_close_date),sales_org_code=coalesce($11,sales_org_code),business_unit_code=coalesce($12,business_unit_code),pipeline_type=coalesce($13,pipeline_type),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(d.erp_customer_id).bind(d.contact_id).bind(&d.name).bind(&d.expected_amount).bind(&cur).bind(d.probability).bind(&d.expected_close_date).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&d.pipeline_type)
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Opportunity")?;
    // 환율은 금액·통화를 저장할 때만 다시 고정한다(D4).
    if d.expected_amount.is_some() || d.currency.is_some() {
        fx::fix_opportunity(&mut tx, id).await?;
    }
    audit(
        &mut *tx,
        &actor,
        "OPPORTUNITY_UPDATED",
        "Opportunity",
        id,
        None,
    )
    .await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        find_scoped(&a.pool, OPP_ROW, "opportunities", "Opportunity", id, &actor).await?,
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stage {
    stage: String,
    reason: Option<String>,
    reason_code: Option<String>,
}

pub async fn change_stage(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<Stage>,
) -> ApiResult<Response> {
    actor.require(SALES_MANAGER)?;
    one_of(
        "stage",
        &d.stage,
        &["DISCOVERY", "PROPOSAL", "NEGOTIATION", "WON", "LOST"],
    )?;
    opt_text("reason", &d.reason, 500)?;
    opt_text("reasonCode", &d.reason_code, 64)?;
    let current = find_scoped(&a.pool, OPP_ROW, "opportunities", "Opportunity", id, &actor).await?;
    let v = version(&h)?;
    let from = s(&current, "stage");
    if !policy::can_transition(policy::OPPORTUNITY, from, &d.stage) {
        return Err(
            problem(409, "Invalid Opportunity transition").detail(format!("{from} -> {}", d.stage))
        );
    }
    if d.stage == "LOST" && d.reason.as_deref().is_none_or(str::is_empty) {
        return Err(problem(400, "Lost reason required"));
    }
    let status = match d.stage.as_str() {
        "WON" => "WON",
        "LOST" => "LOST",
        _ => "OPEN",
    };
    let probability = match d.stage.as_str() {
        "WON" => 100,
        "LOST" => 0,
        _ => current
            .get("probability")
            .and_then(Value::as_i64)
            .unwrap_or(0),
    };
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.opportunities set stage=$4::crm.\"OpportunityStage\",status=$5::crm.\"OpportunityStatus\",close_reason=$6,close_reason_code=coalesce($8,close_reason_code),probability=$7,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.stage).bind(status).bind(&d.reason).bind(probability as i32).bind(&d.reason_code)
        .execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Opportunity")?;
    sqlx::query("insert into crm.opportunity_stage_history(id,company_code,opportunity_id,from_stage,to_stage,changed_by) values($1,$2,$3,$4,$5,$6)")
        .bind(new_id()).bind(&actor.company_code).bind(id).bind(from).bind(&d.stage).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    audit(
        &mut *tx,
        &actor,
        &format!("OPPORTUNITY_{}", d.stage),
        "Opportunity",
        id,
        d.reason.as_deref(),
    )
    .await?;
    if d.stage == "WON" {
        event(&mut *tx, "com.ax.crm.opportunity.won.v1", json!({ "opportunityId": id, "erpCustomerId": current.get("erp_customer_id"), "expectedAmount": s(&current, "expected_amount"), "currency": s(&current, "currency"), "wonAt": chrono::Utc::now(), "companyCode": actor.company_code })).await?;
    }
    let row = find(
        &mut *tx,
        OPP_ROW,
        "opportunities",
        "Opportunity",
        id,
        &actor.company_code,
    )
    .await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Handoff {
    handoff_type: String,
    note: Option<String>,
}

pub async fn request_handoff(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<Handoff>,
) -> ApiResult<Response> {
    actor.require(SALES_MANAGER)?;
    // D2(2026-12-10): 견적은 CRM이 소유하므로 ERP에는 수주만 인계한다. DB enum의 QUOTATION은 과거 이력 호환용으로 남긴다.
    one_of("handoffType", &d.handoff_type, &["SALES_ORDER"])?;
    opt_text("note", &d.note, 500)?;
    let current = find(
        &a.pool,
        OPP_ROW,
        "opportunities",
        "Opportunity",
        id,
        &actor.company_code,
    )
    .await?;
    let v = version(&h)?;
    let customer = current.get("erp_customer_id").and_then(Value::as_str);
    if let Some(reason) = policy::assert_handoff(
        s(&current, "stage"),
        customer,
        s(&current, "handoff_status"),
    ) {
        return Err(problem(409, "ERP Handoff blocked").detail(reason));
    }
    let handoff_id = new_id();
    let correlation = new_id();
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.opportunities set handoff_status='PENDING',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Opportunity")?;
    sqlx::query("insert into crm.external_handoffs(id,company_code,opportunity_id,handoff_type,correlation_id) values($1,$2,$3,$4::crm.\"HandoffType\",$5)")
        .bind(handoff_id).bind(&actor.company_code).bind(id).bind(&d.handoff_type).bind(correlation).execute(&mut *tx).await?;
    audit(
        &mut *tx,
        &actor,
        "ERP_HANDOFF_REQUESTED",
        "Opportunity",
        id,
        d.note.as_deref(),
    )
    .await?;
    let handoff = find(
        &mut *tx,
        ROW,
        "external_handoffs",
        "Handoff",
        handoff_id,
        &actor.company_code,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.erp-handoff.requested.v1", json!({ "handoffId": handoff_id, "correlationId": correlation, "opportunityId": id, "erpCustomerId": customer, "handoffType": d.handoff_type, "requestedAt": handoff.get("requested_at"), "companyCode": actor.company_code })).await?;
    tx.commit().await?;
    out(StatusCode::ACCEPTED, handoff)
}

// ---------- Interaction · Timeline ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InteractionInput {
    erp_customer_id: Option<Uuid>,
    contact_id: Option<Uuid>,
    opportunity_id: Option<Uuid>,
    channel: String,
    subject: String,
    content: Option<String>,
    occurred_at: String,
}

pub async fn list_interactions(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let contact = uuid_filter(&q, "contactId")?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and ($2::uuid is null or contact_id=$2) and ($3::uuid is null or erp_customer_id=$3)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(interactions) from crm.interactions where {filter} order by occurred_at desc limit $4 offset $5"))
        .bind(&actor.company_code).bind(contact).bind(customer).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.interactions where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(contact)
    .bind(customer)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page_no, "size": size, "total": total}),
    )
}

pub async fn create_interaction(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<InteractionInput>,
) -> ApiResult<Response> {
    actor.require(CONTACT_WRITERS)?;
    one_of(
        "channel",
        &d.channel,
        &["MEETING", "PHONE", "EMAIL", "NOTE"],
    )?;
    text("subject", &d.subject, 1, 200)?;
    opt_text("content", &d.content, 10000)?;
    iso_date("occurredAt", &d.occurred_at)?;
    if d.contact_id.is_none() && d.erp_customer_id.is_none() && d.opportunity_id.is_none() {
        return Err(problem(400, "Interaction reference required"));
    }
    if let Some(c) = d.contact_id {
        find_scoped(&a.pool, ROW, "contacts", "Contact", c, &actor).await?;
    }
    if let Some(o) = d.opportunity_id {
        find_scoped(&a.pool, ROW, "opportunities", "Opportunity", o, &actor).await?;
    }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.interactions(id,company_code,erp_customer_id,contact_id,opportunity_id,channel,subject,content,occurred_at,created_by) values($1,$2,$3,$4,$5,$6::crm.\"InteractionChannel\",$7,$8,$9::timestamptz,$10)")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(d.contact_id).bind(d.opportunity_id).bind(&d.channel).bind(&d.subject).bind(d.content.as_deref().unwrap_or("")).bind(&d.occurred_at).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    let row = find(
        &mut *tx,
        ROW,
        "interactions",
        "Interaction",
        id,
        &actor.company_code,
    )
    .await?;
    if let Some(customer) = d.erp_customer_id {
        sqlx::query("insert into crm.timeline_entries(id,dedup_key,company_code,erp_customer_id,source_system,source_type,source_id,occurred_at,summary) values($1,$2,$3,$4,'CRM','Interaction',$5,$6::timestamptz,$7)")
            .bind(new_id()).bind(format!("CRM:Interaction:{id}")).bind(&actor.company_code).bind(customer).bind(id.to_string()).bind(&d.occurred_at).bind(format!("{}: {}", d.channel, d.subject))
            .execute(&mut *tx).await?;
    }
    audit(
        &mut *tx,
        &actor,
        "INTERACTION_RECORDED",
        "Interaction",
        id,
        None,
    )
    .await?;
    event(&mut *tx, "com.ax.crm.interaction.recorded.v1", json!({ "interactionId": id, "erpCustomerId": d.erp_customer_id, "contactId": d.contact_id, "opportunityId": d.opportunity_id, "channel": d.channel, "occurredAt": row.get("occurred_at"), "companyCode": actor.company_code })).await?;
    if a.cfg.ai_mock {
        insight(
            &mut *tx,
            &actor.company_code,
            "INTERACTION_SUMMARY",
            "Interaction",
            id,
            json!([{ "interactionId": id }]),
            &format!("{} 접점에서 {} 주제를 다뤘습니다.", d.channel, d.subject),
            "0.7",
        )
        .await?;
        insight(
            &mut *tx,
            &actor.company_code,
            "NEXT_ACTION",
            "Interaction",
            id,
            json!([{ "interactionId": id }]),
            "담당자가 다음 후속 행동과 기한을 검토하세요.",
            "0.5",
        )
        .await?;
    }
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn timeline(
    State(a): State<App>,
    actor: Actor,
    Path(customer): Path<Uuid>,
    q: Q,
) -> ApiResult<Response> {
    actor.read()?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and erp_customer_id=$2 and ($3 or exists (select 1 from crm.account_hierarchy h where h.company_code=timeline_entries.company_code and h.erp_customer_id=timeline_entries.erp_customer_id and (h.sales_org_code = any($4) or h.business_unit_code = any($5))))";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(timeline_entries) from crm.timeline_entries where {filter} order by occurred_at desc limit $6 offset $7"))
        .bind(&actor.company_code).bind(customer).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.timeline_entries where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(customer)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({"items": items, "page": page_no, "size": size, "total": total}),
    )
}

// ---------- 조회용 Projection (ERP 고객·MDM 품목) ----------

/// 코드·이름 부분 일치 검색어. LIKE 와일드카드를 피하려고 `position()`으로 비교한다.
fn search(q: &HashMap<String, String>) -> ApiResult<Option<String>> {
    q.get("q")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .map(|v| text("q", v, 1, 100).map(|_| v.to_lowercase()))
        .transpose()
}

async fn list_projection(
    a: &App,
    actor: &Actor,
    q: &HashMap<String, String>,
    table: &str,
    code: &str,
    name: &str,
    status: Option<String>,
) -> ApiResult<Response> {
    actor.read()?;
    let term = search(q)?;
    let (page, size) = page(q);
    let filter = format!("company_code=$1 and ($2::text is null or position($2 in lower(coalesce({code},''))) > 0 or position($2 in lower(coalesce({name},''))) > 0) and ($3::text is null or status=$3)");
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(t) from crm.{table} t where {filter} order by {code} asc nulls last limit $4 offset $5"))
        .bind(&actor.company_code).bind(&term).bind(&status).bind(size).bind((page - 1) * size).fetch_all(&a.pool).await?;
    let total: i64 =
        sqlx::query_scalar(&format!("select count(*) from crm.{table} where {filter}"))
            .bind(&actor.company_code)
            .bind(&term)
            .bind(&status)
            .fetch_one(&a.pool)
            .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(items)), "page": page, "size": size, "total": total }),
    )
}

/// ERP/MDM 통합 거래처 마스터 목록. role=CUSTOMER|PARTNER|BOTH 필터와 검색어 q를 지원한다.
pub async fn list_accounts(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let role = q
        .get("role")
        .filter(|v| !v.is_empty())
        .map(|v| {
            let up = v.to_uppercase();
            one_of("role", &up, &["CUSTOMER", "PARTNER", "BOTH"])?;
            Ok::<_, crate::problem::Problem>(up)
        })
        .transpose()?;
    let term = search(&q)?;
    let (page_no, size) = page(&q);
    let base = r#"
        with merged as (
            select
                p.id,
                p.company_code,
                p.erp_customer_id,
                p.customer_code,
                p.customer_name,
                p.status,
                p.country_code,
                p.currency,
                p.roles,
                p.last_event_at,
                coalesce(rp.is_customer, (p.roles ? 'CUSTOMER' or jsonb_array_length(p.roles) = 0)) as is_customer,
                coalesce(rp.is_partner, (p.roles ? 'PARTNER')) as is_partner,
                coalesce(rp.is_prospect, false) as is_prospect,
                rp.customer_segment,
                rp.partner_tier,
                rp.partner_channel_type
            from crm.account_projections p
            left join crm.account_relationship_profiles rp
              on rp.company_code = p.company_code and rp.erp_customer_id = p.erp_customer_id
            where p.company_code = $1
        )
    "#;
    let cond = r#"
        ($2::text is null
          or ($2 = 'CUSTOMER' and is_customer)
          or ($2 = 'PARTNER' and is_partner)
          or ($2 = 'BOTH' and is_customer and is_partner))
        and ($3::text is null
          or coalesce(customer_code, '') ilike $3 escape '\'
          or coalesce(customer_name, '') ilike $3 escape '\')
    "#;
    let total: i64 = sqlx::query_scalar(&format!("{base} select count(*) from merged where {cond}"))
        .bind(&actor.company_code)
        .bind(&role)
        .bind(&term)
        .fetch_one(&a.pool)
        .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "{base} select to_jsonb(t) || jsonb_build_object('is_both', (t.is_customer and t.is_partner)) from merged t where {cond} order by t.customer_code nulls last, t.customer_name nulls last limit $4 offset $5"
    ))
    .bind(&actor.company_code)
    .bind(&role)
    .bind(&term)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

/// MDM 품목 Projection 목록. 포털 제품 선택(예: PRD-E2E-001)용.
pub async fn list_items(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    let status = status_filter(&q, &["DRAFT", "ACTIVE", "INACTIVE", "OBSOLETE"])?;
    list_projection(
        &a,
        &actor,
        &q,
        "item_projections",
        "item_code",
        "item_name",
        status,
    )
    .await
}

/// AI Mock 제안. 사람 승인 전에는 어떤 업무 상태도 바꾸지 않는다.
#[allow(clippy::too_many_arguments)]
async fn insight(
    ex: impl PgExecutor<'_>,
    company: &str,
    kind: &str,
    subject_type: &str,
    subject: Uuid,
    refs: Value,
    content: &str,
    confidence: &str,
) -> ApiResult<()> {
    sqlx::query("insert into crm.insights(id,company_code,insight_type,subject_type,subject_id,input_references,content,confidence,model_version) values($1,$2,$3::crm.\"InsightType\",$4,$5,$6,$7,$8::numeric,'crm-mock-1')")
        .bind(new_id()).bind(company).bind(kind).bind(subject_type).bind(subject).bind(refs).bind(content).bind(confidence)
        .execute(ex).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_applies_defaults_and_bounds() {
        assert_eq!(page(&HashMap::new()), (1, 50));
        assert_eq!(
            page(&HashMap::from([
                (String::from("page"), String::from("2")),
                (String::from("size"), String::from("100"))
            ])),
            (2, 100)
        );
        assert_eq!(
            page(&HashMap::from([
                (String::from("page"), String::from("0")),
                (String::from("size"), String::from("101"))
            ])),
            (1, 100)
        );
    }
}
