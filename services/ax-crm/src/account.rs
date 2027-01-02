// 거래처 계층 overlay API. ERP 거래처 원본은 수정하지 않는다.
use axum::{extract::{Path, State}, http::{HeaderMap, StatusCode}, response::Response};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{auth::Actor, db::{audit, camel, new_id, opt_text, one_of, version}, problem::{problem, ApiResult, Body}, sales::{out, page, Q}, App};

const LEVELS: &[&str] = &["GROUP", "HQ", "SUBSIDIARY", "DIVISION", "PLANT"];
const TIERS: &[&str] = &["BRONZE", "SILVER", "GOLD", "PLATINUM"];
const CHANNELS: &[&str] = &["DISTRIBUTOR", "RESELLER", "SI", "AGENCY", "OTHER"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoleUpdate {
    is_customer: Option<bool>,
    is_partner: Option<bool>,
    is_prospect: Option<bool>,
    customer_segment: Option<String>,
    partner_tier: Option<String>,
    partner_channel_type: Option<String>,
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HierarchyInput {
    erp_customer_id: Uuid,
    parent_erp_customer_id: Option<Uuid>,
    level: String,
    country_code: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HierarchyUpdate {
    parent_erp_customer_id: Option<Uuid>,
    level: Option<String>,
    country_code: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

impl HierarchyUpdate {
    fn check(&self) -> ApiResult<()> {
        if let Some(level) = &self.level { one_of("level", level, LEVELS)?; }
        opt_text("countryCode", &self.country_code, 2)?;
        opt_text("salesOrgCode", &self.sales_org_code, 32)?;
        opt_text("businessUnitCode", &self.business_unit_code, 32)
    }
}

impl HierarchyInput {
    fn check(&self) -> ApiResult<()> {
        one_of("level", &self.level, LEVELS)?;
        if self.parent_erp_customer_id == Some(self.erp_customer_id) {
            return Err(problem(400, "Invalid request").detail("parentErpCustomerId cannot equal erpCustomerId"));
        }
        opt_text("countryCode", &self.country_code, 2)?;
        opt_text("salesOrgCode", &self.sales_org_code, 32)?;
        opt_text("businessUnitCode", &self.business_unit_code, 32)
    }
}

pub async fn list(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let customer = q.0.get("erpCustomerId").map(|v| Uuid::parse_str(v).map_err(|_| problem(400, "Invalid request").detail("erpCustomerId must be a UUID"))).transpose()?;
    let (page_no, size) = page(&q.0);
    let offset = (page_no - 1) * size;
    let filter = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4)))) and ($5::uuid is null or erp_customer_id=$5)";
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.account_hierarchy where {filter}"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer)
        .fetch_one(&a.pool).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!("select to_jsonb(t) from crm.account_hierarchy t where {filter} order by erp_customer_id limit $6 offset $7"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer).bind(size).bind(offset)
        .fetch_all(&a.pool).await?;
    out(StatusCode::OK, json!({"items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total}))
}

pub async fn get(State(a): State<App>, actor: Actor, axum::extract::Path(customer): axum::extract::Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    let row: Option<Value> = sqlx::query_scalar(
        "select jsonb_build_object(\
            'account', to_jsonb(p), \
            'hierarchy', (select to_jsonb(h) from crm.account_hierarchy h where h.company_code=p.company_code and h.erp_customer_id=p.erp_customer_id), \
            'relationship', jsonb_build_object(\
                'isCustomer', coalesce(rp.is_customer, (p.roles ? 'CUSTOMER' or jsonb_array_length(p.roles) = 0)), \
                'isPartner', coalesce(rp.is_partner, (p.roles ? 'PARTNER')), \
                'isProspect', coalesce(rp.is_prospect, false), \
                'customerSegment', rp.customer_segment, \
                'partnerTier', rp.partner_tier, \
                'partnerChannelType', rp.partner_channel_type, \
                'notes', rp.notes, \
                'version', coalesce(rp.version, 0)\
            )\
         ) from crm.account_projections p \
         left join crm.account_relationship_profiles rp on rp.company_code=p.company_code and rp.erp_customer_id=p.erp_customer_id \
         where p.company_code=$1 and p.erp_customer_id=$2 and ($3 or exists (select 1 from crm.account_hierarchy h where h.company_code=p.company_code and h.erp_customer_id=p.erp_customer_id and (h.sales_org_code = any($4) or h.business_unit_code = any($5))))",
    )
    .bind(&actor.company_code).bind(customer).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).fetch_optional(&a.pool).await?;
    row.map(|v| out(StatusCode::OK, camel(v))).unwrap_or_else(|| Err(problem(404, "Account not found")))
}

/// 통합 거래처 마스터의 Customer/Partner 역할 및 등급·채널 오버레이를 갱신한다 (ERP/MDM 원본 비간섭).
pub async fn update_roles(
    State(a): State<App>,
    actor: Actor,
    Path(customer): Path<Uuid>,
    Body(d): Body<RoleUpdate>,
) -> ApiResult<Response> {
    actor.require(&["crm:sales-manager", "crm:admin"])?;
    if let Some(t) = &d.partner_tier {
        one_of("partnerTier", t, TIERS)?;
    }
    if let Some(c) = &d.partner_channel_type {
        one_of("partnerChannelType", c, CHANNELS)?;
    }
    opt_text("customerSegment", &d.customer_segment, 32)?;
    opt_text("notes", &d.notes, 1000)?;
    let exists: bool = sqlx::query_scalar(
        "select exists(select 1 from crm.account_projections where company_code=$1 and erp_customer_id=$2)",
    )
    .bind(&actor.company_code)
    .bind(customer)
    .fetch_one(&a.pool)
    .await?;
    if !exists {
        return Err(problem(404, "Account not found"));
    }
    let mut tx = a.pool.begin().await?;
    let row: Value = sqlx::query_scalar(
        "insert into crm.account_relationship_profiles as t(company_code,erp_customer_id,is_customer,is_partner,is_prospect,customer_segment,partner_tier,partner_channel_type,notes,updated_by) \
         values($1,$2,coalesce($3,true),coalesce($4,false),coalesce($5,false),$6,$7,$8,$9,$10) \
         on conflict (company_code,erp_customer_id) do update set \
           is_customer=coalesce($3,t.is_customer), \
           is_partner=coalesce($4,t.is_partner), \
           is_prospect=coalesce($5,t.is_prospect), \
           customer_segment=coalesce($6,t.customer_segment), \
           partner_tier=coalesce($7,t.partner_tier), \
           partner_channel_type=coalesce($8,t.partner_channel_type), \
           notes=coalesce($9,t.notes), \
           updated_by=excluded.updated_by, \
           version=t.version+1, \
           updated_at=now() \
         returning to_jsonb(t)",
    )
    .bind(&actor.company_code)
    .bind(customer)
    .bind(d.is_customer)
    .bind(d.is_partner)
    .bind(d.is_prospect)
    .bind(&d.customer_segment)
    .bind(&d.partner_tier)
    .bind(&d.partner_channel_type)
    .bind(&d.notes)
    .bind(&actor.actor_id)
    .fetch_one(&mut *tx)
    .await?;
    let note = format!("cust={:?} partner={:?}", d.is_customer, d.is_partner);
    audit(&mut *tx, &actor, "ACCOUNT_ROLES_UPDATED", "AccountRelationshipProfile", customer, Some(&note)).await?;
    tx.commit().await?;
    out(StatusCode::OK, camel(row))
}

pub async fn descendants(State(a): State<App>, actor: Actor, Path(customer): Path<Uuid>, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let (page_no, size) = page(&q.0);
    let scope = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4))))";
    let tree = format!("with recursive tree as (select t.* from crm.account_hierarchy t where {scope} and erp_customer_id=$5 union all select child.* from crm.account_hierarchy child join tree parent on child.company_code=parent.company_code and child.parent_erp_customer_id=parent.erp_customer_id) select to_jsonb(t) from tree t where t.erp_customer_id<>$5 order by t.erp_customer_id limit $6 offset $7");
    let rows: Vec<Value> = sqlx::query_scalar(&tree)
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer).bind(size).bind((page_no - 1) * size)
        .fetch_all(&a.pool).await?;
    let count_sql = format!("with recursive tree as (select t.* from crm.account_hierarchy t where {scope} and erp_customer_id=$5 union all select child.* from crm.account_hierarchy child join tree parent on child.company_code=parent.company_code and child.parent_erp_customer_id=parent.erp_customer_id) select count(*) from tree t where t.erp_customer_id<>$5");
    let total: i64 = sqlx::query_scalar(&count_sql)
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer)
        .fetch_one(&a.pool).await?;
    if total == 0 {
        let root_exists: bool = sqlx::query_scalar(&format!("select exists(select 1 from crm.account_hierarchy where {scope} and erp_customer_id=$5)"))
            .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(customer)
            .fetch_one(&a.pool).await?;
        if !root_exists { return Err(problem(404, "Account hierarchy not found")); }
    }
    out(StatusCode::OK, json!({"items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total}))
}

pub async fn create(State(a): State<App>, actor: Actor, Body(d): Body<HierarchyInput>) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    d.check()?;
    if !actor.has_data_scope(d.sales_org_code.as_deref(), d.business_unit_code.as_deref()) {
        return Err(problem(403, "Forbidden").detail("sales or business data scope is required"));
    }
    let customer_exists: bool = sqlx::query_scalar("select exists(select 1 from crm.account_projections where company_code=$1 and erp_customer_id=$2)")
        .bind(&actor.company_code).bind(d.erp_customer_id).fetch_one(&a.pool).await?;
    if !customer_exists { return Err(problem(404, "ERP customer projection not found")); }
    if let Some(parent) = d.parent_erp_customer_id {
        let parent_exists: bool = sqlx::query_scalar("select exists(select 1 from crm.account_hierarchy where company_code=$1 and erp_customer_id=$2 and ($3 or (sales_org_code = any($4) or business_unit_code = any($5))))")
            .bind(&actor.company_code).bind(parent).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).fetch_one(&a.pool).await?;
        if !parent_exists { return Err(problem(404, "Parent account hierarchy not found")); }
        let cycle: bool = sqlx::query_scalar("with recursive ancestors(id) as (select erp_customer_id from crm.account_hierarchy where company_code=$1 and erp_customer_id=$2 union all select h.parent_erp_customer_id from crm.account_hierarchy h join ancestors a on h.erp_customer_id=a.id where h.company_code=$1 and h.parent_erp_customer_id is not null) select exists(select 1 from ancestors where id=$3)")
            .bind(&actor.company_code).bind(parent).bind(d.erp_customer_id).fetch_one(&a.pool).await?;
        if cycle { return Err(problem(409, "Account hierarchy cycle")); }
    }
    let id = new_id();
    sqlx::query("insert into crm.account_hierarchy(id,company_code,erp_customer_id,parent_erp_customer_id,level,country_code,sales_org_code,business_unit_code) values($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&actor.company_code).bind(d.erp_customer_id).bind(d.parent_erp_customer_id).bind(&d.level).bind(&d.country_code).bind(&d.sales_org_code).bind(&d.business_unit_code).execute(&a.pool).await?;
    let row: Value = sqlx::query_scalar("select to_jsonb(t) from crm.account_hierarchy t where id=$1 and company_code=$2").bind(id).bind(&actor.company_code).fetch_one(&a.pool).await?;
    out(StatusCode::CREATED, camel(row))
}

pub async fn update(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<HierarchyUpdate>) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    d.check()?;
    let current: Value = sqlx::query_scalar("select to_jsonb(t) from crm.account_hierarchy t where id=$1 and company_code=$2")
        .bind(id).bind(&actor.company_code).fetch_optional(&a.pool).await?.ok_or_else(|| problem(404, "Account hierarchy not found"))?;
    let customer = current.get("erp_customer_id").and_then(Value::as_str).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| problem(500, "Invalid account hierarchy"))?;
    let parent = d.parent_erp_customer_id.or_else(|| current.get("parent_erp_customer_id").and_then(Value::as_str).and_then(|v| Uuid::parse_str(v).ok()));
    if parent == Some(customer) { return Err(problem(400, "Invalid request").detail("parentErpCustomerId cannot equal erpCustomerId")); }
    if !actor.has_data_scope(d.sales_org_code.as_deref().or_else(|| current.get("sales_org_code").and_then(Value::as_str)), d.business_unit_code.as_deref().or_else(|| current.get("business_unit_code").and_then(Value::as_str))) {
        return Err(problem(403, "Forbidden").detail("sales or business data scope is required"));
    }
    if let Some(parent) = parent {
        let parent_exists: bool = sqlx::query_scalar("select exists(select 1 from crm.account_hierarchy where company_code=$1 and erp_customer_id=$2 and ($3 or (sales_org_code = any($4) or business_unit_code = any($5))))")
            .bind(&actor.company_code).bind(parent).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).fetch_one(&a.pool).await?;
        if !parent_exists { return Err(problem(404, "Parent account hierarchy not found")); }
        let cycle: bool = sqlx::query_scalar("with recursive ancestors(id) as (select erp_customer_id from crm.account_hierarchy where company_code=$1 and erp_customer_id=$2 union all select h.parent_erp_customer_id from crm.account_hierarchy h join ancestors a on h.erp_customer_id=a.id where h.company_code=$1 and h.parent_erp_customer_id is not null) select exists(select 1 from ancestors where id=$3)")
            .bind(&actor.company_code).bind(parent).bind(customer).fetch_one(&a.pool).await?;
        if cycle { return Err(problem(409, "Account hierarchy cycle")); }
    }
    let expected = version(&h)?;
    let result = sqlx::query("update crm.account_hierarchy set parent_erp_customer_id=coalesce($4,parent_erp_customer_id),level=coalesce($5,level),country_code=coalesce($6,country_code),sales_org_code=coalesce($7,sales_org_code),business_unit_code=coalesce($8,business_unit_code),version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id).bind(&actor.company_code).bind(expected).bind(d.parent_erp_customer_id).bind(&d.level).bind(&d.country_code).bind(&d.sales_org_code).bind(&d.business_unit_code).execute(&a.pool).await?;
    if result.rows_affected() != 1 { return Err(problem(409, "Account hierarchy version conflict")); }
    let row: Value = sqlx::query_scalar("select to_jsonb(t) from crm.account_hierarchy t where id=$1 and company_code=$2").bind(id).bind(&actor.company_code).fetch_one(&a.pool).await?;
    out(StatusCode::OK, camel(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(parent: Option<Uuid>, level: &str) -> HierarchyInput {
        HierarchyInput { erp_customer_id: Uuid::nil(), parent_erp_customer_id: parent, level: level.into(), country_code: None, sales_org_code: None, business_unit_code: None }
    }

    #[test]
    fn hierarchy_rejects_self_parent_and_unknown_level() {
        assert!(input(Some(Uuid::nil()), "HQ").check().is_err());
        assert!(input(None, "UNKNOWN").check().is_err());
        assert!(input(None, "HQ").check().is_ok());
    }

    #[test]
    fn hierarchy_update_rejects_unknown_level() {
        assert!(HierarchyUpdate { parent_erp_customer_id: None, level: Some("UNKNOWN".into()), country_code: None, sales_org_code: None, business_unit_code: None }.check().is_err());
    }

    #[test]
    fn hierarchy_input_requires_valid_level_before_reference_checks() {
        assert!(input(None, "GROUP").check().is_ok());
        assert!(input(None, "SITE").check().is_err());
    }
}
