// PRM Phase 4: 파트너 등급/목표(partner_profiles) 및 ERP 리베이트 결과 읽기 Projection API를 제공한다.
use axum::{
    extract::State,
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, camel, currency, new_id, one_of, opt_text, text, ROW},
    problem::{problem, ApiResult, Body},
    sales::{out, page, Q},
    App,
};

const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const TIERS: &[&str] = &["BRONZE", "SILVER", "GOLD", "PLATINUM"];
const PROFILE_ROW: &str = "to_jsonb(t) || jsonb_build_object('annual_quota_krw', t.annual_quota_krw::text)";
const REBATE_ROW: &str = "to_jsonb(t) || jsonb_build_object('qualifying_sales_amount', t.qualifying_sales_amount::text, 'rebate_rate_pct', t.rebate_rate_pct::text, 'rebate_amount', t.rebate_amount::text)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileInput {
    partner_user_id: String,
    erp_customer_id: Option<Uuid>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    tier: String,
    region_code: Option<String>,
    fiscal_year: i32,
    annual_quota_krw: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RebateSyncInput {
    partner_user_id: String,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    period: String,
    currency: String,
    qualifying_sales_amount: String,
    rebate_rate_pct: String,
    rebate_amount: String,
    erp_voucher_no: Option<String>,
    payout_status: String,
}

pub async fn list_profiles(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let (page_no, size) = page(&q);
    let filter = "t.company_code=$1 and ($2::bool or t.partner_user_id=$3)";
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.partner_profiles t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {PROFILE_ROW} from crm.partner_profiles t where {filter} order by t.fiscal_year desc, t.partner_user_id asc limit $4 offset $5"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn upsert_profile(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<ProfileInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    text("partnerUserId", &d.partner_user_id, 1, 100)?;
    one_of("tier", &d.tier, TIERS)?;
    if !(2020..=2100).contains(&d.fiscal_year) {
        return Err(problem(400, "Invalid request").detail("fiscalYear must be 2020..2100"));
    }
    amount(&Some(d.annual_quota_krw.clone()))?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    opt_text("regionCode", &d.region_code, 32)?;
    let mut tx = a.pool.begin().await?;
    let row: Value = sqlx::query_scalar(&format!(
        "insert into crm.partner_profiles as t(id,company_code,partner_user_id,erp_customer_id,sales_org_code,business_unit_code,tier,region_code,fiscal_year,annual_quota_krw,updated_by) \
         values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::numeric,$11) \
         on conflict (company_code,partner_user_id,fiscal_year) do update set \
           erp_customer_id=excluded.erp_customer_id, sales_org_code=excluded.sales_org_code, business_unit_code=excluded.business_unit_code, \
           tier=excluded.tier, region_code=excluded.region_code, annual_quota_krw=excluded.annual_quota_krw, \
           updated_by=excluded.updated_by, version=t.version+1, updated_at=now() \
         returning {PROFILE_ROW}"
    ))
    .bind(new_id())
    .bind(&actor.company_code)
    .bind(&d.partner_user_id)
    .bind(d.erp_customer_id)
    .bind(&d.sales_org_code)
    .bind(&d.business_unit_code)
    .bind(&d.tier)
    .bind(&d.region_code)
    .bind(d.fiscal_year)
    .bind(&d.annual_quota_krw)
    .bind(&actor.actor_id)
    .fetch_one(&mut *tx)
    .await?;
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .and_then(|v| Uuid::parse_str(v).ok())
        .unwrap_or_default();
    let note = format!("{} FY{} {}", d.partner_user_id, d.fiscal_year, d.tier);
    audit(&mut *tx, &actor, "PARTNER_PROFILE_SET", "PartnerProfile", id, Some(&note)).await?;
    tx.commit().await?;
    out(StatusCode::OK, camel(row))
}

pub async fn list_rebates(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let (page_no, size) = page(&q);
    let filter = "t.company_code=$1 and ($2::bool or t.partner_user_id=$3)";
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.partner_rebate_projections t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {REBATE_ROW} from crm.partner_rebate_projections t where {filter} order by t.period desc, t.partner_user_id asc limit $4 offset $5"
    ))
    .bind(&actor.company_code)
    .bind(is_manager)
    .bind(&actor.actor_id)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

/// ERP가 확정한 리베이트 계산 결과를 CRM 읽기 전용 Projection으로 적재한다(crm:admin 전용).
pub async fn sync_rebate(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<RebateSyncInput>,
) -> ApiResult<Response> {
    actor.require(&["crm:admin"])?;
    text("partnerUserId", &d.partner_user_id, 1, 100)?;
    text("period", &d.period, 4, 16)?;
    let cur = currency(&d.currency)?;
    one_of("payoutStatus", &d.payout_status, &["CALCULATED", "APPROVED", "PAID", "HOLD"])?;
    amount(&Some(d.qualifying_sales_amount.clone()))?;
    amount(&Some(d.rebate_amount.clone()))?;
    opt_text("erpVoucherNo", &d.erp_voucher_no, 100)?;
    let row: Value = sqlx::query_scalar(&format!(
        "insert into crm.partner_rebate_projections as t(id,company_code,partner_user_id,sales_org_code,business_unit_code,period,currency,qualifying_sales_amount,rebate_rate_pct,rebate_amount,erp_voucher_no,payout_status) \
         values($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9::numeric,$10::numeric,$11,$12) \
         on conflict (company_code,partner_user_id,period) do update set \
           currency=excluded.currency, qualifying_sales_amount=excluded.qualifying_sales_amount, rebate_rate_pct=excluded.rebate_rate_pct, \
           rebate_amount=excluded.rebate_amount, erp_voucher_no=excluded.erp_voucher_no, payout_status=excluded.payout_status, \
           source_version=t.source_version+1, synced_at=now() \
         returning {REBATE_ROW}"
    ))
    .bind(new_id())
    .bind(&actor.company_code)
    .bind(&d.partner_user_id)
    .bind(&d.sales_org_code)
    .bind(&d.business_unit_code)
    .bind(&d.period)
    .bind(&cur)
    .bind(&d.qualifying_sales_amount)
    .bind(&d.rebate_rate_pct)
    .bind(&d.rebate_amount)
    .bind(&d.erp_voucher_no)
    .bind(&d.payout_status)
    .fetch_one(&a.pool)
    .await?;
    let _ = ROW;
    out(StatusCode::OK, camel(row))
}
