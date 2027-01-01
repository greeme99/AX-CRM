// Service Request·SLA, Customer Claim·QMS 인계, AI Insight 승인 API (Service-to-Resolution 수직기능).
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{audit, camel, event, new_id, one_of, opt_text, text, version, INSIGHT_ROW, ROW},
    policy,
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, find_customer_scoped, find_scoped, out, page, require_customer_scope, s, status_filter, uuid_filter, Q},
    App,
};

const SERVICE: &[&str] = &["crm:service-agent", "crm:service-manager"];
const SERVICE_MANAGER: &[&str] = &["crm:service-manager"];
const PRIORITIES: &[&str] = &["LOW", "NORMAL", "HIGH", "CRITICAL"];
const SR_STATUS: &[&str] = &["NEW", "TRIAGED", "IN_PROGRESS", "WAITING_CUSTOMER", "RESOLVED", "CLOSED"];
const CLAIM_STATUS: &[&str] = &["RECEIVED", "TRIAGED", "REFERRED_TO_QMS", "RESPONSE_READY", "CLOSED"];
const INSIGHT_STATUS: &[&str] = &["PROPOSED", "ACCEPTED", "REJECTED", "EXPIRED"];

async fn sla_event(ex: impl sqlx::PgExecutor<'_>, request: Uuid, kind: &str, detail: Value) -> ApiResult<()> {
    sqlx::query("insert into crm.sla_events(id,service_request_id,event_type,detail) values($1,$2,$3,$4)")
        .bind(new_id()).bind(request).bind(kind).bind(detail).execute(ex).await?;
    Ok(())
}

// ---------- Service Request ----------

pub async fn list_requests(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, SR_STATUS)?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and ($2 or exists (select 1 from crm.account_hierarchy h where h.company_code=service_requests.company_code and h.erp_customer_id=service_requests.erp_customer_id and (h.sales_org_code = any($3) or h.business_unit_code = any($4)))) and ($5::text is null or status::text=$5) and ($6::uuid is null or erp_customer_id=$6)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(service_requests) from crm.service_requests where {filter} order by priority desc, created_at asc limit $7 offset $8"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(customer).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.service_requests where {filter}"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(customer).fetch_one(&a.pool).await?;
    out(StatusCode::OK, json!({"items": items, "page": page_no, "size": size, "total": total}))
}

pub async fn get_request(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    out(StatusCode::OK, find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewRequest {
    erp_customer_id: Uuid,
    contact_id: Option<Uuid>,
    title: String,
    description: String,
    priority: String,
}

pub async fn create_request(State(a): State<App>, actor: Actor, Body(d): Body<NewRequest>) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    text("title", &d.title, 1, 200)?;
    text("description", &d.description, 1, 10000)?;
    one_of("priority", &d.priority, PRIORITIES)?;
    require_customer_scope(&a.pool, &actor, d.erp_customer_id).await?;
    if let Some(c) = d.contact_id { find_scoped(&a.pool, ROW, "contacts", "Contact", c, &actor).await?; }
    let (response, resolution) = policy::sla_hours(&d.priority).unwrap_or((8, 72));
    let now = Utc::now();
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.service_requests(id,company_code,erp_customer_id,contact_id,title,description,priority,response_due_at,resolution_due_at) values($1,$2,$3,$4,$5,$6,$7::crm.\"Priority\",$8,$9)")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(d.contact_id).bind(&d.title).bind(&d.description).bind(&d.priority)
        .bind(now + Duration::hours(response)).bind(now + Duration::hours(resolution))
        .execute(&mut *tx).await?;
    sla_event(&mut *tx, id, "SLA_ASSIGNED", json!({ "priority": d.priority, "responseHours": response, "resolutionHours": resolution })).await?;
    audit(&mut *tx, &actor, "SERVICE_REQUEST_OPENED", "ServiceRequest", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "service_requests", "Service Request", id, &actor).await?;
    event(&mut *tx, "com.ax.crm.service-request.opened.v1", json!({ "serviceRequestId": id, "erpCustomerId": d.erp_customer_id, "priority": d.priority, "openedAt": row.get("created_at"), "companyCode": actor.company_code })).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assign {
    queue: String,
    assignee_id: String,
}

pub async fn assign_request(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<Assign>) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    text("queue", &d.queue, 1, 100)?;
    text("assigneeId", &d.assignee_id, 1, 100)?;
    let current = find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::SERVICE, s(&current, "status"), "TRIAGED") {
        return Err(problem(409, "Only NEW request can be assigned"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.service_requests set status='TRIAGED',queue=$4,assignee_id=$5,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.queue).bind(&d.assignee_id).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Service Request")?;
    sla_event(&mut *tx, id, "ASSIGNED", json!({ "queue": d.queue, "assigneeId": d.assignee_id, "actorId": actor.actor_id })).await?;
    audit(&mut *tx, &actor, "SERVICE_REQUEST_ASSIGNED", "ServiceRequest", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "service_requests", "Service Request", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatus {
    status: String,
    reason: Option<String>,
}

pub async fn change_request_status(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<ChangeStatus>) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    one_of("status", &d.status, &["IN_PROGRESS", "WAITING_CUSTOMER"])?;
    opt_text("reason", &d.reason, 500)?;
    let current = find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?;
    let v = version(&h)?;
    let from = s(&current, "status");
    if !policy::can_transition(policy::SERVICE, from, &d.status) {
        return Err(problem(409, "Invalid Service Request transition").detail(format!("{from} -> {}", d.status)));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.service_requests set status=$4::crm.\"ServiceRequestStatus\",version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.status).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Service Request")?;
    sla_event(&mut *tx, id, &d.status, json!({ "actorId": actor.actor_id, "reason": d.reason })).await?;
    audit(&mut *tx, &actor, &format!("SERVICE_REQUEST_{}", d.status), "ServiceRequest", id, d.reason.as_deref()).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "service_requests", "Service Request", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resolve {
    resolution_code: String,
    resolution_note: String,
}

pub async fn resolve_request(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<Resolve>) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    text("resolutionCode", &d.resolution_code, 1, 50)?;
    text("resolutionNote", &d.resolution_note, 1, 5000)?;
    let current = find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::SERVICE, s(&current, "status"), "RESOLVED") {
        return Err(problem(409, "Service Request cannot be resolved from current status"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.service_requests set status='RESOLVED',resolution_code=$4,resolution_note=$5,resolved_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.resolution_code).bind(&d.resolution_note).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Service Request")?;
    audit(&mut *tx, &actor, "SERVICE_REQUEST_RESOLVED", "ServiceRequest", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "service_requests", "Service Request", id, &actor).await?;
    event(&mut *tx, "com.ax.crm.service-request.resolved.v1", json!({ "serviceRequestId": id, "resolutionCode": d.resolution_code, "resolvedAt": row.get("resolved_at"), "companyCode": actor.company_code })).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn close_request(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap) -> ApiResult<Response> {
    actor.require(SERVICE_MANAGER)?;
    let current = find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::SERVICE, s(&current, "status"), "CLOSED") {
        return Err(problem(409, "Only RESOLVED request can be closed"));
    }
    let r = sqlx::query("update crm.service_requests set status='CLOSED',closed_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&a.pool).await?;
    conflict(r.rows_affected(), "Service Request")?;
    audit(&a.pool, &actor, "SERVICE_REQUEST_CLOSED", "ServiceRequest", id, None).await?;
    out(StatusCode::OK, find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?)
}

/// 서비스 요청의 SLA 이벤트 이력을 조회한다.
pub async fn list_sla_events(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    find_customer_scoped(&a.pool, ROW, "service_requests", "Service Request", id, &actor).await?;
    let items: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(e) from crm.sla_events e where e.service_request_id=$1 order by e.occurred_at asc",
    )
    .bind(id)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": camel(Value::Array(items)) }))
}

/// 서비스 요청 SLA 요약(전체·미해결·초과·준수율)을 반환한다.
pub async fn requests_summary(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let scope = "company_code=$1 and ($2 or exists (select 1 from crm.account_hierarchy h where h.company_code=service_requests.company_code and h.erp_customer_id=service_requests.erp_customer_id and (h.sales_org_code = any($3) or h.business_unit_code = any($4))))";
    let row: Value = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'total', count(*), \
            'openCount', count(*) filter (where status not in ('RESOLVED','CLOSED')), \
            'resolvedCount', count(*) filter (where status='RESOLVED'), \
            'closedCount', count(*) filter (where status='CLOSED'), \
            'overdueCount', count(*) filter (where status not in ('RESOLVED','CLOSED') and resolution_due_at < now()), \
            'slaComplianceRate', case when count(*) = 0 then null else round((count(*) filter (where (resolved_at is not null and resolved_at <= resolution_due_at) or (resolved_at is null and status not in ('RESOLVED','CLOSED') and resolution_due_at >= now())))::numeric * 100 / count(*), 1)::float8 end\
         ) from crm.service_requests where {scope}"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_one(&a.pool)
    .await?;
    out(StatusCode::OK, row)
}

// ---------- Customer Claim ----------

pub async fn list_claims(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, CLAIM_STATUS)?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and ($2 or exists (select 1 from crm.account_hierarchy h where h.company_code=customer_claims.company_code and h.erp_customer_id=customer_claims.erp_customer_id and (h.sales_org_code = any($3) or h.business_unit_code = any($4)))) and ($5::text is null or status::text=$5) and ($6::uuid is null or erp_customer_id=$6)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(customer_claims) from crm.customer_claims where {filter} order by created_at desc limit $7 offset $8"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(customer).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.customer_claims where {filter}"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(&status).bind(customer).fetch_one(&a.pool).await?;
    out(StatusCode::OK, json!({"items": items, "page": page_no, "size": size, "total": total}))
}

pub async fn get_claim(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    out(StatusCode::OK, find_customer_scoped(&a.pool, ROW, "customer_claims", "Customer Claim", id, &actor).await?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewClaim {
    erp_customer_id: Uuid,
    contact_id: Option<Uuid>,
    product_id: Option<Uuid>,
    title: String,
    description: String,
    severity: String,
}

pub async fn create_claim(State(a): State<App>, actor: Actor, Body(d): Body<NewClaim>) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    text("title", &d.title, 1, 200)?;
    text("description", &d.description, 1, 10000)?;
    one_of("severity", &d.severity, PRIORITIES)?;
    require_customer_scope(&a.pool, &actor, d.erp_customer_id).await?;
    if let Some(c) = d.contact_id { find_scoped(&a.pool, ROW, "contacts", "Contact", c, &actor).await?; }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.customer_claims(id,company_code,erp_customer_id,contact_id,product_id,title,description,severity) values($1,$2,$3,$4,$5,$6,$7,$8::crm.\"Priority\")")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(d.contact_id).bind(d.product_id).bind(&d.title).bind(&d.description).bind(&d.severity)
        .execute(&mut *tx).await?;
    audit(&mut *tx, &actor, "CUSTOMER_CLAIM_RECEIVED", "CustomerClaim", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    event(&mut *tx, "com.ax.crm.customer-claim.received.v1", json!({ "claimId": id, "erpCustomerId": d.erp_customer_id, "productId": d.product_id, "severity": d.severity, "receivedAt": row.get("created_at"), "companyCode": actor.company_code })).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn refer_claim(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap) -> ApiResult<Response> {
    actor.require(&["crm:service-manager", "crm:quality-liaison"])?;
    let current = find_customer_scoped(&a.pool, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::CLAIM, s(&current, "status"), "REFERRED_TO_QMS") {
        return Err(problem(409, "Claim cannot be referred from current status"));
    }
    let correlation = new_id();
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.customer_claims set status='REFERRED_TO_QMS',qms_correlation_id=$4,customer_communication_status='IN_PROGRESS',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(correlation).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Customer Claim")?;
    audit(&mut *tx, &actor, "CUSTOMER_CLAIM_REFERRED", "CustomerClaim", id, None).await?;
    event(&mut *tx, "com.ax.crm.customer-claim.referred.v1", json!({
        "claimId": id, "qmsCorrelationId": correlation, "erpCustomerId": current.get("erp_customer_id"), "productId": current.get("product_id"),
        "severity": current.get("severity"), "title": current.get("title"), "referredAt": Utc::now(), "companyCode": actor.company_code,
    })).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::ACCEPTED, row)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloseClaim {
    customer_response: String,
}

pub async fn close_claim(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<CloseClaim>) -> ApiResult<Response> {
    actor.require(SERVICE_MANAGER)?;
    text("customerResponse", &d.customer_response, 1, 10000)?;
    let current = find_customer_scoped(&a.pool, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::CLAIM, s(&current, "status"), "CLOSED") {
        return Err(problem(409, "QMS response must be ready before Claim closure"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.customer_claims set status='CLOSED',customer_response=$4,customer_communication_status='SENT',closed_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(&d.customer_response).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Customer Claim")?;
    audit(&mut *tx, &actor, "CUSTOMER_CLAIM_CLOSED", "CustomerClaim", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    event(&mut *tx, "com.ax.crm.customer-claim.closed.v1", json!({ "claimId": id, "qmsCaseId": current.get("qms_case_id"), "closedAt": row.get("closed_at"), "companyCode": actor.company_code })).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

/// 고객 클레임 분류(RECEIVED → TRIAGED) 전이를 처리한다.
pub async fn triage_claim(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap) -> ApiResult<Response> {
    actor.require(SERVICE)?;
    let current = find_customer_scoped(&a.pool, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    let v = version(&h)?;
    if !policy::can_transition(policy::CLAIM, s(&current, "status"), "TRIAGED") {
        return Err(problem(409, "Only RECEIVED claim can be triaged"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.customer_claims set status='TRIAGED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    conflict(r.rows_affected(), "Customer Claim")?;
    audit(&mut *tx, &actor, "CUSTOMER_CLAIM_TRIAGED", "CustomerClaim", id, None).await?;
    let row = find_customer_scoped(&mut *tx, ROW, "customer_claims", "Customer Claim", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

/// 고객 클레임 상태별 요약(접수·분류·QMS 조사·회신 준비·종결)을 반환한다.
pub async fn claims_summary(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let scope = "company_code=$1 and ($2 or exists (select 1 from crm.account_hierarchy h where h.company_code=customer_claims.company_code and h.erp_customer_id=customer_claims.erp_customer_id and (h.sales_org_code = any($3) or h.business_unit_code = any($4))))";
    let row: Value = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'total', count(*), \
            'receivedCount', count(*) filter (where status='RECEIVED'), \
            'triagedCount', count(*) filter (where status='TRIAGED'), \
            'referredCount', count(*) filter (where status='REFERRED_TO_QMS'), \
            'responseReadyCount', count(*) filter (where status='RESPONSE_READY'), \
            'closedCount', count(*) filter (where status='CLOSED')\
         ) from crm.customer_claims where {scope}"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .fetch_one(&a.pool)
    .await?;
    out(StatusCode::OK, row)
}

// ---------- AI Insight (Human-in-the-loop) ----------

pub async fn list_insights(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, INSIGHT_STATUS)?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and ($2::text is null or status::text=$2)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select {INSIGHT_ROW} from crm.insights t where {filter} order by generated_at desc limit $3 offset $4"))
        .bind(&actor.company_code).bind(&status).bind(size).bind(offset).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.insights where {filter}"))
        .bind(&actor.company_code).bind(&status).fetch_one(&a.pool).await?;
    out(StatusCode::OK, json!({"items": items, "page": page_no, "size": size, "total": total}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reject {
    reason: String,
}

async fn decide(a: App, actor: Actor, id: Uuid, h: HeaderMap, next: &str, reason: Option<String>) -> ApiResult<Response> {
    // 기존 NestJS 기준선과 같이 역할 미지정 쓰기 규칙(crm:operator 이상)을 적용한다.
    actor.write()?;
    let current = find(&a.pool, INSIGHT_ROW, "insights", "Insight", id, &actor.company_code).await?;
    let v = version(&h)?;
    if !policy::insight_decision(s(&current, "status"), next) {
        return Err(problem(409, "Insight already decided"));
    }
    let r = sqlx::query("update crm.insights set status=$4::crm.\"InsightStatus\",reviewed_by=$5,review_reason=$6,reviewed_at=now(),version=version+1 where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).bind(next).bind(&actor.actor_id).bind(&reason).execute(&a.pool).await?;
    conflict(r.rows_affected(), "Insight")?;
    audit(&a.pool, &actor, &format!("INSIGHT_{next}"), "Insight", id, reason.as_deref()).await?;
    out(StatusCode::OK, find(&a.pool, INSIGHT_ROW, "insights", "Insight", id, &actor.company_code).await?)
}

pub async fn accept_insight(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap) -> ApiResult<Response> {
    decide(a, actor, id, h, "ACCEPTED", None).await
}

pub async fn reject_insight(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<Reject>) -> ApiResult<Response> {
    text("reason", &d.reason, 1, 500)?;
    decide(a, actor, id, h, "REJECTED", Some(d.reason)).await
}

/// 실시간 CRM 데이터(장기 정체 기회, SLA 초과 서비스 요청, 고액 협상 단계 기회)를 분석해 Human-in-the-loop 제안을 생성한다.
pub async fn generate_insights(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.require(&["crm:sales-representative", "crm:sales-manager", "crm:admin"])?;
    let mut created: i64 = 0;

    // 1. 14일 이상 업데이트 없는 진행 중 기회
    let stale: Vec<(Uuid, String)> = sqlx::query_as(
        "select id, name from crm.opportunities where company_code=$1 and status='OPEN' and updated_at < now() - interval '14 days' \
         and not exists (select 1 from crm.insights i where i.company_code=$1 and i.subject_id=opportunities.id and i.status='PROPOSED' and i.insight_type='NEXT_ACTION') limit 10",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    for (id, name) in stale {
        let content = format!("[장기 정체] Opportunity '{name}'가 14일 이상 갱신되지 않았습니다. 고객 접촉 또는 단계 점검이 필요합니다.");
        sqlx::query("insert into crm.insights(id,company_code,insight_type,subject_type,subject_id,input_references,content,confidence,model_version) values($1,$2,'NEXT_ACTION','Opportunity',$3,$4,$5,0.8200,'crm-rule-engine-v1')")
            .bind(new_id()).bind(&actor.company_code).bind(id).bind(json!({"rule":"stale-opp-14d"})).bind(content)
            .execute(&a.pool).await?;
        created += 1;
    }

    // 2. SLA 해결 기한 초과 서비스 요청
    let overdue: Vec<(Uuid, String)> = sqlx::query_as(
        "select id, title from crm.service_requests where company_code=$1 and status not in ('RESOLVED','CLOSED') and resolution_due_at < now() \
         and not exists (select 1 from crm.insights i where i.company_code=$1 and i.subject_id=service_requests.id and i.status='PROPOSED' and i.insight_type='NEXT_ACTION') limit 10",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    for (id, title) in overdue {
        let content = format!("[SLA 초과] 서비스 요청 '{title}'의 해결 기한이 경과했습니다. 우선 배정 및 고객 안내가 필요합니다.");
        sqlx::query("insert into crm.insights(id,company_code,insight_type,subject_type,subject_id,input_references,content,confidence,model_version) values($1,$2,'NEXT_ACTION','ServiceRequest',$3,$4,$5,0.9500,'crm-rule-engine-v1')")
            .bind(new_id()).bind(&actor.company_code).bind(id).bind(json!({"rule":"sla-overdue"})).bind(content)
            .execute(&a.pool).await?;
        created += 1;
    }

    // 3. 협상 단계(NEGOTIATION) 기회
    let neg: Vec<(Uuid, String)> = sqlx::query_as(
        "select id, name from crm.opportunities where company_code=$1 and stage='NEGOTIATION' and status='OPEN' \
         and not exists (select 1 from crm.insights i where i.company_code=$1 and i.subject_id=opportunities.id and i.status='PROPOSED' and i.insight_type='INTERACTION_SUMMARY') limit 10",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;
    for (id, name) in neg {
        let content = format!("[수주 임박] Opportunity '{name}'가 협상 단계입니다. 최종 견적·조건 확인 후 수주(WON) 전환 및 ERP 인계를 준비하세요.");
        sqlx::query("insert into crm.insights(id,company_code,insight_type,subject_type,subject_id,input_references,content,confidence,model_version) values($1,$2,'INTERACTION_SUMMARY','Opportunity',$3,$4,$5,0.7800,'crm-rule-engine-v1')")
            .bind(new_id()).bind(&actor.company_code).bind(id).bind(json!({"rule":"negotiation-followup"})).bind(content)
            .execute(&a.pool).await?;
        created += 1;
    }

    out(StatusCode::OK, json!({ "generatedCount": created, "engine": "crm-rule-engine-v1" }))
}

/// 경영진·영업 분석용 통합 요약(장기 공급 계약·결재 대기·AI 제안)을 반환한다.
pub async fn executive_summary(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let row: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'activeAgreements', (select count(*) from crm.sales_agreements where company_code=$1 and status='ACTIVE'), \
            'pendingApprovals', (select count(*) from crm.approval_requests where company_code=$1 and status='PENDING'), \
            'proposedInsights', (select count(*) from crm.insights where company_code=$1 and status='PROPOSED'), \
            'activeRoutingRules', (select count(*) from crm.lead_routing_rules where company_code=$1 and active=true)\
         )",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;
    out(StatusCode::OK, row)
}

