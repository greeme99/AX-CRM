// MDM 데이터 품질(완성도)·중복 탐지·담당자 병합(CRM 소유) 및 계보 현황 API를 제공한다.
use axum::{extract::State, http::StatusCode, response::Response};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Actor,
    db::{audit, camel},
    problem::{problem, ApiResult, Body},
    sales::out,
    App,
};

const STEWARD: &[&str] = &["crm:sales-manager", "crm:admin"];

/// 거래처·담당자·품목·사용자 프로필의 데이터 완성도·동기화 현황을 반환한다.
pub async fn quality_summary(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let accounts: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'total', count(*), \
            'withCountry', count(*) filter (where country_code is not null and country_code <> ''), \
            'withCurrency', count(*) filter (where currency is not null and currency <> ''), \
            'withHierarchy', (select count(*) from crm.account_hierarchy h where h.company_code=$1), \
            'withRelationship', (select count(*) from crm.account_relationship_profiles rp where rp.company_code=$1), \
            'lastSyncedAt', max(last_event_at)\
         ) from crm.account_projections where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let contacts: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'total', count(*), \
            'withEmail', count(*) filter (where email is not null and email <> ''), \
            'withPhone', count(*) filter (where phone is not null and phone <> ''), \
            'withAccount', count(*) filter (where erp_customer_id is not null), \
            'consentGranted', count(*) filter (where consent_status='GRANTED'), \
            'consentUnknown', count(*) filter (where consent_status='UNKNOWN')\
         ) from crm.contacts where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let items: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'total', count(*), \
            'activeCount', count(*) filter (where status='ACTIVE'), \
            'lastSyncedAt', max(last_event_at)\
         ) from crm.item_projections where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let users_cached: i64 = sqlx::query_scalar(
        "select count(*) from crm.user_profiles where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let recent_audits: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select action, resource, resource_id, actor_id, reason, created_at \
            from crm.audit_logs where company_code=$1 \
            and action in ('ACCOUNT_ROLES_UPDATED','CONTACT_MERGED','EXCHANGE_RATE_SET','PARTNER_PROFILE_SET') \
            order by created_at desc limit 10\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    let scores: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'completeness', case when (select count(*) from crm.contacts where company_code=$1)=0 then 100.0 else round((select count(*) filter (where email is not null and email<>'') from crm.contacts where company_code=$1)::numeric * 100 / (select count(*) from crm.contacts where company_code=$1), 1)::float8 end, \
            'validity', case when (select count(*) from crm.contacts where company_code=$1 and email is not null and email<>'')=0 then 100.0 else round((select count(*) filter (where email ~ '^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$') from crm.contacts where company_code=$1 and email is not null and email<>'')::numeric * 100 / (select count(*) from crm.contacts where company_code=$1 and email is not null and email<>''), 1)::float8 end, \
            'accuracy', case when (select count(*) from crm.contacts where company_code=$1 and email is not null and email<>'')=0 then 100.0 else round(((select count(*) from crm.contacts where company_code=$1 and email is not null and email<>'') - (select coalesce(sum(c-1),0) from (select count(*) as c from crm.contacts where company_code=$1 and email is not null and email<>'' group by lower(trim(email)) having count(*)>1) d))::numeric * 100 / (select count(*) from crm.contacts where company_code=$1 and email is not null and email<>''), 1)::float8 end\
         )",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    out(
        StatusCode::OK,
        json!({
            "accounts": accounts,
            "contacts": contacts,
            "items": items,
            "scores": scores,
            "userProfilesCached": users_cached,
            "recentAudits": camel(Value::Array(recent_audits)),
        }),
    )
}

/// 거래처·담당자·Lead의 중복 후보를 실시간 탐지한다 (Salesforce/Dynamics 중복 탐지 기준).
pub async fn duplicates(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;

    let dup_accounts: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('matchKey', k, 'count', c, 'ids', ids) from (\
            select lower(trim(customer_name)) as k, count(*) as c, jsonb_agg(erp_customer_id) as ids \
            from crm.account_projections where company_code=$1 and customer_name is not null and trim(customer_name) <> '' \
            group by 1 having count(*) > 1 order by c desc limit 20\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    let dup_contacts: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('matchKey', k, 'count', c, 'ids', ids) from (\
            select lower(trim(email)) as k, count(*) as c, jsonb_agg(id) as ids \
            from crm.contacts where company_code=$1 and email is not null and trim(email) <> '' \
            group by 1 having count(*) > 1 order by c desc limit 20\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    let dup_leads: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('matchKey', k, 'count', c, 'ids', ids) from (\
            select lower(trim(prospect_name)) as k, count(*) as c, jsonb_agg(id) as ids \
            from crm.leads where company_code=$1 and status not in ('DISQUALIFIED','CONVERTED') \
            group by 1 having count(*) > 1 order by c desc limit 20\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    out(
        StatusCode::OK,
        json!({
            "accounts": dup_accounts,
            "contacts": dup_contacts,
            "leads": dup_leads,
        }),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MergeContactsInput {
    master_contact_id: Uuid,
    duplicate_contact_id: Uuid,
}

/// 중복 담당자 레코드를 마스터 담당자로 원자적 병합한다 (CRM 소유 참조만 이관).
pub async fn merge_contacts(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<MergeContactsInput>,
) -> ApiResult<Response> {
    actor.require(STEWARD)?;
    if d.master_contact_id == d.duplicate_contact_id {
        return Err(problem(400, "Invalid request").detail("master and duplicate contact IDs must differ"));
    }
    let mut tx = a.pool.begin().await?;
    let m_ok: bool = sqlx::query_scalar("select exists(select 1 from crm.contacts where company_code=$1 and id=$2)")
        .bind(&actor.company_code).bind(d.master_contact_id).fetch_one(&mut *tx).await?;
    let d_ok: bool = sqlx::query_scalar("select exists(select 1 from crm.contacts where company_code=$1 and id=$2)")
        .bind(&actor.company_code).bind(d.duplicate_contact_id).fetch_one(&mut *tx).await?;
    if !m_ok || !d_ok {
        return Err(problem(404, "Contact not found"));
    }
    for tbl in ["opportunities", "interactions", "service_requests", "customer_claims"] {
        sqlx::query(&format!("update crm.{tbl} set contact_id=$3 where company_code=$1 and contact_id=$2"))
            .bind(&actor.company_code)
            .bind(d.duplicate_contact_id)
            .bind(d.master_contact_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("delete from crm.contacts where company_code=$1 and id=$2")
        .bind(&actor.company_code)
        .bind(d.duplicate_contact_id)
        .execute(&mut *tx)
        .await?;
    let note = format!("merged {} into {}", d.duplicate_contact_id, d.master_contact_id);
    audit(&mut *tx, &actor, "CONTACT_MERGED", "Contact", d.master_contact_id, Some(&note)).await?;
    tx.commit().await?;
    out(
        StatusCode::OK,
        json!({
            "masterContactId": d.master_contact_id,
            "removedContactId": d.duplicate_contact_id,
            "status": "MERGED",
        }),
    )
}
