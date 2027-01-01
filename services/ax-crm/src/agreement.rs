// 장기 공급 계약(Sales Agreement, Salesforce Manufacturing Cloud 벤치마킹) API를 제공한다.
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
    db::{amount, audit, camel, currency, new_id, opt_text, text, version},
    problem::{problem, ApiResult, Body},
    sales::{conflict, find, out, page, s, status_filter, Q},
    App,
};

const SALES: &[&str] = &["crm:sales-representative", "crm:sales-manager", "crm:admin"];
const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];
const STATUSES: &[&str] = &["DRAFT", "ACTIVE", "CLOSED"];
const ROW: &str = "to_jsonb(t) || jsonb_build_object('target_quantity', t.target_quantity::text, 'target_amount', t.target_amount::text, 'fx_rate', t.fx_rate::text, 'target_amount_krw', t.target_amount_krw::text)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgreementInput {
    agreement_no: Option<String>,
    erp_customer_id: Option<Uuid>,
    item_id: Option<Uuid>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    title: Option<String>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    target_quantity: Option<String>,
    uom: Option<String>,
    currency: Option<String>,
    target_amount: Option<String>,
    notes: Option<String>,
}

pub async fn list_agreements(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, STATUSES)?;
    let (page_no, size) = page(&q);
    let filter = r#"t.company_code=$1
        and (
            $2::bool
            or t.owner_id=$3
            or (
                cardinality($4::text[]) > 0
                and (t.sales_org_code = any($4) or t.business_unit_code = any($5))
            )
        )
        and ($6::text is null or t.status=$6)"#;
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.sales_agreements t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.actor_id)
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .fetch_one(&a.pool)
    .await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {ROW} from crm.sales_agreements t where {filter} order by t.start_date desc, t.created_at desc limit $7 offset $8"
    ))
    .bind(&actor.company_code)
    .bind(actor.unrestricted_scope())
    .bind(&actor.actor_id)
    .bind(&actor.sales_org_codes)
    .bind(&actor.business_unit_codes)
    .bind(&status)
    .bind(size)
    .bind((page_no - 1) * size)
    .fetch_all(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({ "items": camel(Value::Array(rows)), "page": page_no, "size": size, "total": total }),
    )
}

pub async fn create_agreement(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<AgreementInput>,
) -> ApiResult<Response> {
    actor.require(SALES)?;
    let no = d
        .agreement_no
        .as_deref()
        .ok_or_else(|| problem(400, "Invalid request").detail("agreementNo is required"))?;
    text("agreementNo", no, 1, 64)?;
    let customer = d
        .erp_customer_id
        .ok_or_else(|| problem(400, "Invalid request").detail("erpCustomerId is required"))?;
    let title = d
        .title
        .as_deref()
        .ok_or_else(|| problem(400, "Invalid request").detail("title is required"))?;
    text("title", title, 1, 200)?;
    let start = d
        .start_date
        .ok_or_else(|| problem(400, "Invalid request").detail("startDate is required"))?;
    let end = d
        .end_date
        .ok_or_else(|| problem(400, "Invalid request").detail("endDate is required"))?;
    if end < start {
        return Err(problem(400, "Invalid request").detail("endDate must be on or after startDate"));
    }
    let qty = d
        .target_quantity
        .as_deref()
        .ok_or_else(|| problem(400, "Invalid request").detail("targetQuantity is required"))?;
    amount(&Some(qty.to_owned()))?;
    if !qty.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        return Err(problem(400, "Invalid request").detail("targetQuantity must be positive"));
    }
    amount(&d.target_amount)?;
    let cur = currency(d.currency.as_deref().unwrap_or("KRW"))?;
    let uom = d.uom.as_deref().unwrap_or("EA");
    text("uom", uom, 1, 16)?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    opt_text("notes", &d.notes, 2000)?;
    if !actor.has_data_scope(d.sales_org_code.as_deref(), d.business_unit_code.as_deref()) {
        return Err(problem(403, "Forbidden").detail("data scope does not include requested org"));
    }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    let ins = sqlx::query("insert into crm.sales_agreements(id,company_code,agreement_no,erp_customer_id,item_id,sales_org_code,business_unit_code,title,start_date,end_date,target_quantity,uom,currency,target_amount,owner_id,notes) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::numeric,$12,$13,$14::numeric,$15,$16) on conflict (company_code,agreement_no) do nothing")
        .bind(id)
        .bind(&actor.company_code)
        .bind(no)
        .bind(customer)
        .bind(d.item_id)
        .bind(&d.sales_org_code)
        .bind(&d.business_unit_code)
        .bind(title)
        .bind(start)
        .bind(end)
        .bind(qty)
        .bind(uom)
        .bind(&cur)
        .bind(&d.target_amount)
        .bind(&actor.actor_id)
        .bind(&d.notes)
        .execute(&mut *tx)
        .await?;
    if ins.rows_affected() == 0 {
        return Err(problem(409, "Agreement number already exists"));
    }
    if d.target_amount.is_some() {
        let fixed: Option<Uuid> = sqlx::query_scalar(
            "update crm.sales_agreements o set fx_rate=r.rate, fx_rate_date=r.rate_date, target_amount_krw=round(o.target_amount*r.rate, 4) \
             from crm.sales_agreements s cross join lateral (select 1::numeric as rate, current_date as rate_date where s.currency='KRW' union all (select e.rate_to_krw, e.rate_date from crm.exchange_rates e where e.company_code=s.company_code and e.currency=s.currency and e.rate_date<=current_date order by e.rate_date desc limit 1) limit 1) r \
             where o.id=$1 and s.id=o.id returning o.id",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        if fixed.is_none() {
            return Err(problem(422, "Exchange rate not found")
                .detail("register a KRW exchange rate for the currency on or before today"));
        }
    }
    audit(&mut *tx, &actor, "SALES_AGREEMENT_CREATED", "SalesAgreement", id, Some(no)).await?;
    let row = find(&mut *tx, ROW, "sales_agreements", "SalesAgreement", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn transition_agreement(
    State(a): State<App>,
    actor: Actor,
    Path((id, action)): Path<(Uuid, String)>,
    h: HeaderMap,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let v = version(&h)?;
    let (from, to, audit_action) = match action.as_str() {
        "activate" => ("DRAFT", "ACTIVE", "SALES_AGREEMENT_ACTIVATED"),
        "close" => ("ACTIVE", "CLOSED", "SALES_AGREEMENT_CLOSED"),
        _ => return Err(problem(404, "Action not found")),
    };
    let current = find(&a.pool, ROW, "sales_agreements", "SalesAgreement", id, &actor.company_code).await?;
    if !actor.has_data_scope(
        current.get("sales_org_code").and_then(Value::as_str),
        current.get("business_unit_code").and_then(Value::as_str),
    ) {
        return Err(problem(404, "SalesAgreement not found"));
    }
    if s(&current, "status") != from {
        return Err(problem(409, "Invalid agreement status transition"));
    }
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.sales_agreements set status=$4,version=version+1,updated_at=now() where id=$1 and company_code=$2 and version=$3")
        .bind(id)
        .bind(&actor.company_code)
        .bind(v)
        .bind(to)
        .execute(&mut *tx)
        .await?;
    conflict(r.rows_affected(), "SalesAgreement")?;
    audit(&mut *tx, &actor, audit_action, "SalesAgreement", id, None).await?;
    let row = find(&mut *tx, ROW, "sales_agreements", "SalesAgreement", id, &actor.company_code).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

/// 계약 기간·고객·품목 기준 Forecast/수주/출하 달성률을 계산한다.
pub async fn agreement_variance(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.read()?;
    let ag = find(&a.pool, ROW, "sales_agreements", "SalesAgreement", id, &actor.company_code).await?;
    if !actor.has_data_scope(
        ag.get("sales_org_code").and_then(Value::as_str),
        ag.get("business_unit_code").and_then(Value::as_str),
    ) {
        return Err(problem(404, "SalesAgreement not found"));
    }
    let customer = Uuid::parse_str(s(&ag, "erp_customer_id")).unwrap_or_default();
    let item_id = ag.get("item_id").and_then(Value::as_str).and_then(|v| Uuid::parse_str(v).ok());
    let start = NaiveDate::parse_from_str(s(&ag, "start_date"), "%Y-%m-%d").unwrap_or_default();
    let end = NaiveDate::parse_from_str(s(&ag, "end_date"), "%Y-%m-%d").unwrap_or_default();
    let sums: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'forecastQuantity', coalesce(sum(quantity), 0)::text, \
            'actualOrderQuantity', coalesce(sum(actual_quantity), 0)::text, \
            'shippedQuantity', coalesce(sum(shipped_quantity), 0)::text, \
            'recordCount', count(*)\
         ) from crm.sales_forecasts \
         where company_code=$1 and erp_customer_id=$2 \
           and ($3::uuid is null or item_id=$3) \
           and forecast_month between $4 and $5 \
           and status <> 'SUPERSEDED'",
    )
    .bind(&actor.company_code)
    .bind(customer)
    .bind(item_id)
    .bind(start)
    .bind(end)
    .fetch_one(&a.pool)
    .await?;
    out(
        StatusCode::OK,
        json!({
            "agreement": camel(ag),
            "progress": sums,
        }),
    )
}
