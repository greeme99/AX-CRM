// 제조·장기 공급 영업 물량 전망을 관리하고 SCM 제출 이벤트를 발행한다.
use std::collections::HashMap;

use axum::{extract::{Path, State}, http::{HeaderMap, StatusCode}, response::Response};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, camel, event, new_id, one_of, opt_text, text, version},
    problem::{problem, ApiResult, Body},
    sales::{find_scoped, page, out, status_filter, uuid_filter, Q, SALES},
    App,
};

const PIPELINES: &[&str] = &["STANDARD", "OEM_PART", "CHANNEL", "PROCUREMENT"];
const STATUSES: &[&str] = &["DRAFT", "SUBMITTED", "SUPERSEDED"];
const SCM_STATUSES: &[&str] = &["PENDING", "PUBLISHED", "REJECTED"];
const ROW: &str = "to_jsonb(t) || jsonb_build_object('quantity', t.quantity::text)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ForecastInput {
    pipeline_type: String,
    erp_customer_id: Uuid,
    item_id: Uuid,
    opportunity_id: Option<Uuid>,
    forecast_month: String,
    quantity: String,
    uom: String,
    notes: Option<String>,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
}

fn check_input(d: &ForecastInput) -> ApiResult<()> {
    one_of("pipelineType", &d.pipeline_type, PIPELINES)?;
    let month = NaiveDate::parse_from_str(&d.forecast_month, "%Y-%m-%d")
        .map_err(|_| problem(400, "Invalid request").detail("forecastMonth must be an ISO date"))?;
    if month.day() != 1 {
        return Err(problem(400, "Invalid request").detail("forecastMonth must be the first day of a month"));
    }
    let quantity = Some(d.quantity.clone());
    amount(&quantity)?;
    if d.quantity.chars().all(|c| !c.is_ascii_digit() || c == '0') {
        return Err(problem(400, "Invalid request").detail("quantity must be greater than zero"));
    }
    text("uom", &d.uom, 1, 20)?;
    opt_text("notes", &d.notes, 2000)?;
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    Ok(())
}

fn require_scope(actor: &Actor, d: &ForecastInput) -> ApiResult<()> {
    if actor.has_data_scope(d.sales_org_code.as_deref(), d.business_unit_code.as_deref()) {
        Ok(())
    } else {
        Err(problem(403, "Forbidden").detail("sales or business data scope is required"))
    }
}

fn month_filter(q: &HashMap<String, String>, key: &str) -> ApiResult<Option<NaiveDate>> {
    q.get(key)
        .map(|v| {
            let month = NaiveDate::parse_from_str(v, "%Y-%m-%d")
                .map_err(|_| problem(400, "Invalid request").detail(format!("{key} must be an ISO date")))?;
            if month.day() != 1 {
                return Err(problem(400, "Invalid request").detail(format!("{key} must be the first day of a month")));
            }
            Ok(month)
        })
        .transpose()
}

pub async fn summary(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let from = month_filter(&q, "forecastMonthFrom")?;
    let to = month_filter(&q, "forecastMonthTo")?;
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(problem(400, "Invalid request").detail("forecastMonthFrom must not be after forecastMonthTo"));
    }
    let pipeline = q.get("pipelineType").map(|v| one_of("pipelineType", v, PIPELINES).map(|_| v.clone())).transpose()?;
    let scm_status = q.get("scmStatus").map(|v| one_of("scmStatus", v, SCM_STATUSES).map(|_| v.clone())).transpose()?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let item = uuid_filter(&q, "itemId")?;
    let filter = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4)))) and ($5::date is null or forecast_month >= $5) and ($6::date is null or forecast_month <= $6) and ($7::text is null or pipeline_type=$7) and ($8::text is null or scm_status=$8) and ($9::uuid is null or erp_customer_id=$9) and ($10::uuid is null or item_id=$10)";
    let rows: Vec<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('forecastMonth', to_char(forecast_month, 'YYYY-MM-DD'), 'pipelineType', pipeline_type, 'scmStatus', scm_status, 'uom', uom, 'quantity', sum(quantity)::text, 'actualQuantity', sum(coalesce(actual_quantity, 0))::text, 'shippedQuantity', sum(coalesce(shipped_quantity, 0))::text, 'varianceQuantity', (sum(quantity) - sum(coalesce(actual_quantity, 0)))::text, 'shipmentVarianceQuantity', (sum(quantity) - sum(coalesce(shipped_quantity, 0)))::text, 'recordCount', count(*)) from crm.sales_forecasts t where {filter} group by forecast_month,pipeline_type,scm_status,uom order by forecast_month,pipeline_type,scm_status"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
        .bind(from).bind(to).bind(&pipeline).bind(&scm_status).bind(customer).bind(item).fetch_all(&a.pool).await?;
    out(StatusCode::OK, json!({"items": rows}))
}

async fn item_exists(a: &App, actor: &Actor, item: Uuid) -> ApiResult<()> {
    let found: bool = sqlx::query_scalar("select exists (select 1 from crm.item_projections where id=$1 and company_code=$2 and status='ACTIVE')")
        .bind(item).bind(&actor.company_code).fetch_one(&a.pool).await?;
    if found { Ok(()) } else { Err(problem(404, "Item not found")) }
}

pub async fn list(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let status = status_filter(&q, STATUSES)?;
    let scm_status = q.get("scmStatus").map(|v| one_of("scmStatus", v, SCM_STATUSES).map(|_| v.clone())).transpose()?;
    let customer = uuid_filter(&q, "erpCustomerId")?;
    let item = uuid_filter(&q, "itemId")?;
    let pipeline = q.get("pipelineType").map(|v| one_of("pipelineType", v, PIPELINES).map(|_| v.clone())).transpose()?;
    let (page_no, size) = page(&q);
    let filter = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4)))) and ($5::text is null or status=$5) and ($6::text is null or scm_status=$6) and ($7::text is null or pipeline_type=$7) and ($8::uuid is null or erp_customer_id=$8) and ($9::uuid is null or item_id=$9)";
    let items: Vec<Value> = sqlx::query_scalar(&format!("select {ROW} from crm.sales_forecasts t where {filter} order by forecast_month desc, updated_at desc limit $10 offset $11"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
        .bind(&status).bind(&scm_status).bind(&pipeline).bind(customer).bind(item).bind(size).bind((page_no - 1) * size).fetch_all(&a.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from crm.sales_forecasts t where {filter}"))
        .bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
        .bind(&status).bind(&scm_status).bind(&pipeline).bind(customer).bind(item).fetch_one(&a.pool).await?;
    out(StatusCode::OK, json!({"items": camel(Value::Array(items)), "page": page_no, "size": size, "total": total}))
}

pub async fn get(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    out(StatusCode::OK, find_scoped(&a.pool, ROW, "sales_forecasts", "Sales forecast", id, &actor).await?)
}

pub async fn revisions(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>) -> ApiResult<Response> {
    actor.read()?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!("with recursive family as (select t.* from crm.sales_forecasts t where t.id=$1 and t.company_code=$2 and ($3 or (cardinality($4::text[]) > 0 and (t.sales_org_code = any($4) or t.business_unit_code = any($5)))) union select parent.* from crm.sales_forecasts parent join family child on child.supersedes_id=parent.id where parent.company_code=$2 union select child.* from crm.sales_forecasts child join family parent on child.supersedes_id=parent.id where child.company_code=$2) select {ROW} from family t order by t.created_at asc"))
        .bind(id).bind(&actor.company_code).bind(actor.unrestricted_scope()).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
        .fetch_all(&a.pool).await?;
    if rows.is_empty() {
        return Err(problem(404, "Sales forecast not found"));
    }
    out(StatusCode::OK, json!({"items": camel(Value::Array(rows))}))
}

pub async fn create(State(a): State<App>, actor: Actor, Body(d): Body<ForecastInput>) -> ApiResult<Response> {
    actor.require(SALES)?;
    check_input(&d)?;
    require_scope(&actor, &d)?;
    item_exists(&a, &actor, d.item_id).await?;
    if let Some(opportunity) = d.opportunity_id {
        find_scoped(&a.pool, "to_jsonb(t)", "opportunities", "Opportunity", opportunity, &actor).await?;
    }
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query("insert into crm.sales_forecasts(id,company_code,pipeline_type,erp_customer_id,item_id,opportunity_id,forecast_month,quantity,uom,notes,sales_org_code,business_unit_code,owner_id) values($1,$2,$3,$4,$5,$6,$7::date,$8::numeric,$9,$10,$11,$12,$13)")
        .bind(id).bind(&actor.company_code).bind(&d.pipeline_type).bind(d.erp_customer_id).bind(d.item_id).bind(d.opportunity_id)
        .bind(&d.forecast_month).bind(&d.quantity).bind(&d.uom).bind(&d.notes).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&actor.actor_id)
        .execute(&mut *tx).await?;
    audit(&mut *tx, &actor, "SALES_FORECAST_CREATED", "SalesForecast", id, d.notes.as_deref()).await?;
    let row = find_scoped(&mut *tx, ROW, "sales_forecasts", "Sales forecast", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

pub async fn submit(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap) -> ApiResult<Response> {
    actor.require(SALES)?;
    let current = find_scoped(&a.pool, ROW, "sales_forecasts", "Sales forecast", id, &actor).await?;
    if !actor.has_role("crm:sales-manager") && current.get("owner_id").and_then(Value::as_str) != Some(&actor.actor_id) {
        return Err(problem(403, "Forbidden").detail("forecast owner or sales manager role is required"));
    }
    let v = version(&h)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("update crm.sales_forecasts set status='SUBMITTED',submitted_at=now(),version=version+1,updated_at=now() where id=$1 and company_code=$2 and status='DRAFT' and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    if r.rows_affected() != 1 {
        return Err(problem(409, "Sales forecast version conflict or already submitted"));
    }
    audit(&mut *tx, &actor, "SALES_FORECAST_SUBMITTED", "SalesForecast", id, None).await?;
    event(&mut *tx, "com.ax.crm.sales-forecast.submitted.v1", json!({
        "forecastId": id, "companyCode": actor.company_code, "pipelineType": current.get("pipeline_type"),
        "erpCustomerId": current.get("erp_customer_id"), "itemId": current.get("item_id"),
        "forecastMonth": current.get("forecast_month"), "quantity": current.get("quantity"),
        "uom": current.get("uom"), "version": v + 1, "ownerId": current.get("owner_id")
    })).await?;
    let row = find_scoped(&mut *tx, ROW, "sales_forecasts", "Sales forecast", id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::OK, row)
}

pub async fn supersede(State(a): State<App>, actor: Actor, Path(id): Path<Uuid>, h: HeaderMap, Body(d): Body<ForecastInput>) -> ApiResult<Response> {
    actor.require(SALES)?;
    check_input(&d)?;
    require_scope(&actor, &d)?;
    item_exists(&a, &actor, d.item_id).await?;
    if let Some(opportunity) = d.opportunity_id {
        find_scoped(&a.pool, "to_jsonb(t)", "opportunities", "Opportunity", opportunity, &actor).await?;
    }
    let current = find_scoped(&a.pool, ROW, "sales_forecasts", "Sales forecast", id, &actor).await?;
    if !actor.has_role("crm:sales-manager") && current.get("owner_id").and_then(Value::as_str) != Some(&actor.actor_id) {
        return Err(problem(403, "Forbidden").detail("forecast owner or sales manager role is required"));
    }
    let v = version(&h)?;
    let new_id = new_id();
    let mut tx = a.pool.begin().await?;
    let changed = sqlx::query("update crm.sales_forecasts set status='SUPERSEDED',version=version+1,updated_at=now() where id=$1 and company_code=$2 and status='SUBMITTED' and version=$3")
        .bind(id).bind(&actor.company_code).bind(v).execute(&mut *tx).await?;
    if changed.rows_affected() != 1 {
        return Err(problem(409, "Only a submitted forecast can be superseded"));
    }
    sqlx::query("insert into crm.sales_forecasts(id,company_code,pipeline_type,erp_customer_id,item_id,opportunity_id,forecast_month,quantity,uom,notes,sales_org_code,business_unit_code,owner_id,supersedes_id) values($1,$2,$3,$4,$5,$6,$7::date,$8::numeric,$9,$10,$11,$12,$13,$14)")
        .bind(new_id).bind(&actor.company_code).bind(&d.pipeline_type).bind(d.erp_customer_id).bind(d.item_id).bind(d.opportunity_id)
        .bind(&d.forecast_month).bind(&d.quantity).bind(&d.uom).bind(&d.notes).bind(&d.sales_org_code).bind(&d.business_unit_code).bind(&actor.actor_id).bind(id)
        .execute(&mut *tx).await?;
    audit(&mut *tx, &actor, "SALES_FORECAST_SUPERSEDED", "SalesForecast", id, d.notes.as_deref()).await?;
    audit(&mut *tx, &actor, "SALES_FORECAST_REVISION_CREATED", "SalesForecast", new_id, Some("supersedes submitted forecast")).await?;
    let row = find_scoped(&mut *tx, ROW, "sales_forecasts", "Sales forecast", new_id, &actor).await?;
    tx.commit().await?;
    out(StatusCode::CREATED, row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_must_start_on_first_day() {
        assert!(NaiveDate::parse_from_str("2027-01-01", "%Y-%m-%d").is_ok());
        assert_eq!(NaiveDate::parse_from_str("2027-01-15", "%Y-%m-%d").unwrap().day(), 15);
    }

    #[test]
    fn month_range_requires_ascending_months() {
        let q = HashMap::from([
            (String::from("forecastMonthFrom"), String::from("2027-03-01")),
            (String::from("forecastMonthTo"), String::from("2027-02-01")),
        ]);
        let from = month_filter(&q, "forecastMonthFrom").unwrap().unwrap();
        let to = month_filter(&q, "forecastMonthTo").unwrap().unwrap();
        assert!(from > to);
    }
}
