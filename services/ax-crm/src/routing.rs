// 리드 자동 배정 규칙(리캐치 벤치마킹) 등록·수정·조회 및 자동 배정 실행 API를 제공한다.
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
    db::{audit, camel, event, new_id, one_of, opt_text, text, version, ROW},
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, find_scoped, out, page, s, Q},
    App,
};

const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const MODES: &[&str] = &["INTERNAL", "PARTNER"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleInput {
    name: Option<String>,
    priority: Option<i32>,
    active: Option<bool>,
    country_code: Option<String>,
    product_group: Option<String>,
    source: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    assign_mode: Option<String>,
    assign_owner_id: Option<String>,
    accept_hours: Option<i32>,
}

impl RuleInput {
    fn check(&self, create: bool) -> ApiResult<()> {
        match (&self.name, create) {
            (Some(n), _) => text("name", n, 1, 120)?,
            (None, true) => text("name", "", 1, 120)?,
            _ => {}
        }
        if let Some(p) = self.priority {
            if !(1..=9999).contains(&p) {
                return Err(problem(400, "Invalid request").detail("priority must be 1..9999"));
            }
        }
        opt_text("countryCode", &self.country_code, 8)?;
        opt_text("productGroup", &self.product_group, 64)?;
        opt_text("source", &self.source, 50)?;
        opt_text("salesOrgCode", &self.sales_org_code, 32)?;
        opt_text("businessUnitCode", &self.business_unit_code, 32)?;
        if let Some(m) = &self.assign_mode {
            one_of("assignMode", m, MODES)?;
        }
        match (&self.assign_owner_id, create) {
            (Some(o), _) => text("assignOwnerId", o, 1, 100)?,
            (None, true) => text("assignOwnerId", "", 1, 100)?,
            _ => {}
        }
        if let Some(h) = self.accept_hours {
            if !(1..=720).contains(&h) {
                return Err(problem(400, "Invalid request").detail("acceptHours must be 1..720"));
            }
        }
        Ok(())
    }
}

pub async fn list_rules(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let (page_no, size) = page(&q);
    let active_only = q.get("active").and_then(|v| v.parse::<bool>().ok());
    let filter = "t.company_code=$1 and ($2::bool is null or t.active=$2)";
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.lead_routing_rules t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(active_only)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {ROW} from crm.lead_routing_rules t where {filter} order by t.priority asc, t.created_at asc limit $3 offset $4"
    ))
    .bind(&actor.company_code)
    .bind(active_only)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn create_rule(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<RuleInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    d.check(true)?;
    let id = new_id();
    let mode = d.assign_mode.as_deref().unwrap_or("INTERNAL");
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.lead_routing_rules(id,company_code,name,priority,active,country_code,product_group,source,sales_org_code,business_unit_code,assign_mode,assign_owner_id,accept_hours,created_by) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)")
        .bind(id)
        .bind(&actor.company_code)
        .bind(&d.name)
        .bind(d.priority.unwrap_or(100))
        .bind(d.active.unwrap_or(true))
        .bind(&d.country_code)
        .bind(&d.product_group)
        .bind(&d.source)
        .bind(&d.sales_org_code)
        .bind(&d.business_unit_code)
        .bind(mode)
        .bind(&d.assign_owner_id)
        .bind(d.accept_hours.unwrap_or(48))
        .bind(&actor.actor_id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut *tx,
        &actor,
        "LEAD_ROUTING_RULE_CREATED",
        "LeadRoutingRule",
        id,
        d.name.as_deref(),
    )
    .await?;
    let row = find(&mut *tx, ROW, "lead_routing_rules", "LeadRoutingRule", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn update_rule(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<RuleInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    d.check(false)?;
    let v = version(&h)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.lead_routing_rules set name=coalesce($4,name),priority=coalesce($5,priority),active=coalesce($6,active),country_code=coalesce($7,country_code),product_group=coalesce($8,product_group),source=coalesce($9,source),sales_org_code=coalesce($10,sales_org_code),business_unit_code=coalesce($11,business_unit_code),assign_mode=coalesce($12,assign_mode),assign_owner_id=coalesce($13,assign_owner_id),accept_hours=coalesce($14,accept_hours),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id)
        .bind(&actor.company_code)
        .bind(v)
        .bind(&d.name)
        .bind(d.priority)
        .bind(d.active)
        .bind(&d.country_code)
        .bind(&d.product_group)
        .bind(&d.source)
        .bind(&d.sales_org_code)
        .bind(&d.business_unit_code)
        .bind(&d.assign_mode)
        .bind(&d.assign_owner_id)
        .bind(d.accept_hours)
        .execute(&mut *tx)
        .await?;
    conflict(r.rows_affected(), "LeadRoutingRule")?;
    audit(
        &mut *tx,
        &actor,
        "LEAD_ROUTING_RULE_UPDATED",
        "LeadRoutingRule",
        id,
        None,
    )
    .await?;
    let row = find(&mut *tx, ROW, "lead_routing_rules", "LeadRoutingRule", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteRequest {
    country_code: Option<String>,
    product_group: Option<String>,
}

/// 조건에 일치하는 최우선 활성 규칙으로 Lead를 자동 배정한다.
pub async fn auto_route_lead(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
    h: HeaderMap,
    Body(d): Body<RouteRequest>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    opt_text("countryCode", &d.country_code, 8)?;
    opt_text("productGroup", &d.product_group, 64)?;
    let v = version(&h)?;
    let lead = find_scoped(&a.pool, ROW, "leads", "Lead", id, &actor).await?;
    let status = s(&lead, "status");
    if status == "CONVERTED" || status == "DISQUALIFIED" {
        return Err(problem(409, "Closed Lead cannot be routed"));
    }
    let source = lead.get("source").and_then(Value::as_str);
    let sales_org = lead.get("sales_org_code").and_then(Value::as_str);
    let bu = lead.get("business_unit_code").and_then(Value::as_str);

    let rule: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.lead_routing_rules t \
         where t.company_code=$1 and t.active=true \
           and (t.country_code is null or lower(t.country_code)=lower(coalesce($2,''))) \
           and (t.product_group is null or lower(t.product_group)=lower(coalesce($3,''))) \
           and (t.source is null or lower(t.source)=lower(coalesce($4,''))) \
           and (t.sales_org_code is null or t.sales_org_code=coalesce($5,'')) \
           and (t.business_unit_code is null or t.business_unit_code=coalesce($6,'')) \
         order by t.priority asc, t.created_at asc limit 1",
    )
    .bind(&actor.company_code)
    .bind(&d.country_code)
    .bind(&d.product_group)
    .bind(source)
    .bind(sales_org)
    .bind(bu)
    .fetch_optional(&a.pool)
    .await?;

    let rule = rule.ok_or_else(|| {
        problem(422, "No matching routing rule")
            .detail("no active lead routing rule matched this lead")
    })?;
    let rule_id = Uuid::parse_str(s(&rule, "id")).unwrap_or_default();
    let mode = s(&rule, "assign_mode");
    let target_owner = s(&rule, "assign_owner_id");
    let accept_hours = rule.get("accept_hours").and_then(Value::as_i64).unwrap_or(48);

    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.leads set owner_id=$4,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id)
        .bind(&actor.company_code)
        .bind(v)
        .bind(target_owner)
        .execute(&mut *tx)
        .await?;
    conflict(r.rows_affected(), "Lead")?;

    let mut assignment: Option<Value> = None;
    if mode == "PARTNER" {
        sqlx::query("update crm.partner_lead_assignments set status='EXPIRED' where company_code=$1 and lead_id=$2 and status='ASSIGNED' and accept_by < now()")
            .bind(&actor.company_code)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let aid = new_id();
        let accept_by = Utc::now() + Duration::hours(accept_hours);
        let inserted: Option<Value> = sqlx::query_scalar(
            "insert into crm.partner_lead_assignments(id,company_code,lead_id,assigned_to,assigned_by,status,accept_by) values($1,$2,$3,$4,$5,'ASSIGNED',$6) on conflict do nothing returning to_jsonb(partner_lead_assignments)",
        )
        .bind(aid)
        .bind(&actor.company_code)
        .bind(id)
        .bind(target_owner)
        .bind(&actor.actor_id)
        .bind(accept_by)
        .fetch_optional(&mut *tx)
        .await?;
        assignment = inserted.or(None);
        if assignment.is_none() {
            return Err(problem(409, "Lead already has an active partner assignment"));
        }
    }

    let detail = format!("rule={rule_id} mode={mode} target={target_owner}");
    audit(&mut *tx, &actor, "LEAD_AUTO_ROUTED", "Lead", id, Some(&detail)).await?;
    event(
        &mut *tx,
        "com.ax.crm.lead.auto-routed.v1",
        json!({
            "leadId": id,
            "ruleId": rule_id,
            "ruleName": s(&rule, "name"),
            "assignMode": mode,
            "assignedTo": target_owner,
            "companyCode": actor.company_code,
            "routedAt": Utc::now(),
        }),
    )
    .await?;
    let updated = find(&mut *tx, ROW, "leads", "Lead", id, &actor.company_code).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({
            "lead": camel(updated),
            "rule": camel(rule),
            "assignment": assignment.map(camel),
        }),
    )
}
