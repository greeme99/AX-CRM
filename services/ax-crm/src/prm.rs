// PRM MVP Deal Registration 등록·조회 API를 제공한다.
use axum::{extract::State, http::StatusCode, response::Response};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{amount, audit, currency, event, new_id, opt_text, text},
    problem::{problem, ApiResult, Body},
    sales::{out, page, require_customer_scope, Q},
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

fn row() -> &'static str {
    "to_jsonb(t) || jsonb_build_object('duplicate_candidate_count', (select count(*) from crm.partner_deal_registrations d2 where d2.company_code=t.company_code and d2.id<>t.id and d2.status in ('SUBMITTED','UNDER_REVIEW','APPROVED') and ((t.erp_customer_id is not null and d2.erp_customer_id=t.erp_customer_id) or lower(d2.prospect_name)=lower(t.prospect_name))))"
}

pub async fn list(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.require(DEAL_READERS)?;
    let (page_no, size) = page(&q);
    let offset = (page_no - 1) * size;
    let owner: Option<&str> = (!manager(&actor)).then_some(actor.actor_id.as_str());
    let filter = "t.company_code=$1 and ($2::text is null or t.submitted_by=$2)";
    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.partner_deal_registrations t where {filter}"
    ))
    .bind(&actor.company_code)
    .bind(owner)
    .fetch_one(&a.pool)
    .await?;
    let sql = format!("select {} from crm.partner_deal_registrations t where {filter} order by t.created_at desc limit $3 offset $4", row());
    let items = sqlx::query_scalar::<_, Value>(&sql)
        .bind(&actor.company_code)
        .bind(owner)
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
}
