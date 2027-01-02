// CRM·PRM 통합 대시보드 집계 API(Funnel, Donut, 추이, 팀/파트너 성과)를 제공한다.
use axum::{
    extract::State,
    http::StatusCode,
    response::Response,
};
use serde_json::{json, Value};

use crate::{
    auth::Actor,
    db::camel,
    problem::ApiResult,
    sales::{out, Q},
    App,
};

/// CRM 대시보드(리드·파이프라인·전망·소스·팀 성과·최근/Top N·최근 활동)를 반환한다.
pub async fn crm_overview(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let top_n: i64 = q
        .get("topN")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(5)
        .clamp(1, 50);
    let scope = "company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (sales_org_code = any($3) or business_unit_code = any($4))))";
    let un = actor.unrestricted_scope();

    let lead_kpis: Value = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'totalLeads', count(*), \
            'newLeads', count(*) filter (where status='NEW'), \
            'qualifyingLeads', count(*) filter (where status='QUALIFYING'), \
            'qualifiedLeads', count(*) filter (where status='QUALIFIED'), \
            'convertedLeads', count(*) filter (where status='CONVERTED'), \
            'disqualifiedLeads', count(*) filter (where status='DISQUALIFIED'), \
            'leadConversionRate', case when count(*)=0 then 0 else round(count(*) filter (where status='CONVERTED')::numeric * 100 / count(*), 1)::float8 end\
         ) from crm.leads where {scope}"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_one(&a.pool).await?;

    let opp_kpis: Value = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'totalOpportunities', count(*), \
            'openOpportunities', count(*) filter (where status='OPEN'), \
            'wonOpportunities', count(*) filter (where status='WON'), \
            'lostOpportunities', count(*) filter (where status='LOST'), \
            'openPipelineAmount', coalesce(sum(coalesce(expected_amount_krw, expected_amount)) filter (where status='OPEN'), 0)::text, \
            'wonAmount', coalesce(sum(coalesce(expected_amount_krw, expected_amount)) filter (where status='WON'), 0)::text, \
            'winRate', case when count(*) filter (where status in ('WON','LOST'))=0 then 0 else round(count(*) filter (where status='WON')::numeric * 100 / count(*) filter (where status in ('WON','LOST')), 1)::float8 end\
         ) from crm.opportunities where {scope}"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_one(&a.pool).await?;

    let total_contacts: i64 = sqlx::query_scalar(&format!(
        "select count(*) from crm.contacts where {scope}"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_one(&a.pool).await?;

    let activity_count: i64 = sqlx::query_scalar(
        "select count(*) from crm.interactions where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool).await?;

    let lead_sources: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('label', k, 'count', c) from (\
            select coalesce(nullif(trim(source), ''), '미지정') as k, count(*) as c \
            from crm.leads where {scope} group by 1 order by c desc limit 6\
         ) t"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let pipeline_stages: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'stage', stage::text, \
            'count', count(*), \
            'amount', coalesce(sum(coalesce(expected_amount_krw, expected_amount)), 0)::text\
         ) from crm.opportunities where {scope} group by stage order by \
         case stage::text when 'OPEN' then 1 when 'DISCOVERY' then 2 when 'PROPOSAL' then 3 when 'NEGOTIATION' then 4 when 'WON' then 5 else 6 end"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let forecast_trend: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object(\
            'label', to_char(forecast_month, 'YYYY-MM'), \
            'forecastQty', coalesce(sum(quantity), 0)::float8, \
            'actualQty', coalesce(sum(actual_quantity), 0)::float8, \
            'shippedQty', coalesce(sum(shipped_quantity), 0)::float8\
         ) from crm.sales_forecasts where {scope} and status <> 'SUPERSEDED' \
         group by forecast_month order by forecast_month asc limit 8"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let team_performance: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object(\
            'ownerId', o.owner_id, \
            'ownerName', up.display_name, \
            'deals', count(*), \
            'wonDeals', count(*) filter (where o.status='WON'), \
            'amount', coalesce(sum(coalesce(o.expected_amount_krw, o.expected_amount)), 0)::text, \
            'winRate', case when count(*)=0 then 0 else round(count(*) filter (where o.status='WON')::numeric * 100 / count(*), 1)::float8 end\
         ) from crm.opportunities o \
         left join crm.user_profiles up on up.company_code=o.company_code and up.user_id=o.owner_id \
         where o.company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (o.sales_org_code = any($3) or o.business_unit_code = any($4)))) \
         group by o.owner_id, up.display_name order by sum(coalesce(o.expected_amount_krw, o.expected_amount)) desc nulls last limit 6",
    )
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let recent_leads: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select l.id, l.prospect_name, l.contact_name, l.source, l.status::text, l.owner_id, up.display_name as owner_name, l.updated_at \
            from crm.leads l left join crm.user_profiles up on up.company_code=l.company_code and up.user_id=l.owner_id \
            where l.company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (l.sales_org_code = any($3) or l.business_unit_code = any($4)))) \
            order by l.updated_at desc limit 6\
         ) t",
    )
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let recent_opportunities: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select o.id, o.name, o.pipeline_type, o.stage::text, o.status::text, o.expected_amount::text, o.currency, o.expected_amount_krw::text, o.probability, o.expected_close_date, o.owner_id, up.display_name as owner_name \
            from crm.opportunities o left join crm.user_profiles up on up.company_code=o.company_code and up.user_id=o.owner_id \
            where o.company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (o.sales_org_code = any($3) or o.business_unit_code = any($4)))) \
            order by o.updated_at desc limit 6\
         ) t",
    )
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_all(&a.pool).await?;

    let recent_activities: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select i.id, i.channel::text, i.subject, i.created_by, up.display_name as created_by_name, i.occurred_at, \
                   c.full_name as contact_name, \
                   ap.customer_name, \
                   o.name as opportunity_name \
            from crm.interactions i \
            left join crm.user_profiles up on up.company_code=i.company_code and up.user_id=i.created_by \
            left join crm.contacts c on c.id=i.contact_id and c.company_code=i.company_code \
            left join crm.account_projections ap on ap.erp_customer_id=i.erp_customer_id and ap.company_code=i.company_code \
            left join crm.opportunities o on o.id=i.opportunity_id and o.company_code=i.company_code \
            where i.company_code=$1 order by i.occurred_at desc limit 6\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool).await?;

    let top_leads: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select l.id, l.prospect_name, l.contact_name, l.source, l.status::text, l.owner_id, up.display_name as owner_name, l.updated_at \
            from crm.leads l left join crm.user_profiles up on up.company_code=l.company_code and up.user_id=l.owner_id \
            where l.company_code=$1 and ($2 or (cardinality($3::text[]) > 0 and (l.sales_org_code = any($3) or l.business_unit_code = any($4)))) \
              and l.status not in ('DISQUALIFIED','CONVERTED') \
            order by case l.status::text when 'QUALIFIED' then 1 when 'QUALIFYING' then 2 else 3 end, l.updated_at desc \
            limit $5\
         ) t",
    )
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(top_n)
    .fetch_all(&a.pool).await?;

    let top_opportunities: Vec<Value> = sqlx::query_scalar(&format!(
        "select to_jsonb(t) from (\
            select id, name, pipeline_type, stage::text, status::text, expected_amount::text, currency, expected_amount_krw::text, probability, expected_close_date, owner_id \
            from crm.opportunities where {scope} and status='OPEN' \
            order by coalesce(expected_amount_krw, expected_amount) desc nulls last, updated_at desc \
            limit $5\
         ) t"
    ))
    .bind(&actor.company_code).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes).bind(top_n)
    .fetch_all(&a.pool).await?;

    let lead_funnel = json!([
        { "stage": "NEW", "label": "신규 (New)", "count": lead_kpis["newLeads"] },
        { "stage": "QUALIFYING", "label": "검토 중 (Qualifying)", "count": lead_kpis["qualifyingLeads"] },
        { "stage": "QUALIFIED", "label": "적격 (Qualified)", "count": lead_kpis["qualifiedLeads"] },
        { "stage": "CONVERTED", "label": "전환 (Converted)", "count": lead_kpis["convertedLeads"] }
    ]);

    out(
        StatusCode::OK,
        json!({
            "kpis": {
                "totalLeads": lead_kpis["totalLeads"],
                "newLeads": lead_kpis["newLeads"],
                "qualifiedLeads": lead_kpis["qualifiedLeads"],
                "convertedLeads": lead_kpis["convertedLeads"],
                "leadConversionRate": lead_kpis["leadConversionRate"],
                "totalContacts": total_contacts,
                "activityCount": activity_count,
                "totalOpportunities": opp_kpis["totalOpportunities"],
                "openOpportunities": opp_kpis["openOpportunities"],
                "wonOpportunities": opp_kpis["wonOpportunities"],
                "openPipelineAmount": opp_kpis["openPipelineAmount"],
                "wonAmount": opp_kpis["wonAmount"],
                "winRate": opp_kpis["winRate"],
            },
            "leadFunnel": lead_funnel,
            "leadSources": lead_sources,
            "pipelineStages": pipeline_stages,
            "forecastTrend": forecast_trend,
            "teamPerformance": team_performance,
            "recentLeads": camel(Value::Array(recent_leads)),
            "recentOpportunities": camel(Value::Array(recent_opportunities)),
            "topLeads": camel(Value::Array(top_leads)),
            "topOpportunities": camel(Value::Array(top_opportunities)),
            "topN": top_n,
            "recentActivities": camel(Value::Array(recent_activities)),
        }),
    )
}

/// PRM 대시보드(Deal 퍼널·배정/견적 분포·MDF 집행·파트너 등급/목표·리베이트)를 반환한다.
pub async fn prm_overview(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let is_manager = actor.has_role("crm:sales-manager") || actor.unrestricted_scope();
    let un = actor.unrestricted_scope();

    let deal_kpis: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'totalDeals', count(*), \
            'submittedDeals', count(*) filter (where status in ('SUBMITTED','UNDER_REVIEW')), \
            'approvedDeals', count(*) filter (where status='APPROVED'), \
            'convertedDeals', count(*) filter (where status='CONVERTED'), \
            'rejectedDeals', count(*) filter (where status='REJECTED'), \
            'conflictDeals', count(*) filter (where status='CONFLICT'), \
            'approvalRate', case when count(*) filter (where status in ('APPROVED','CONVERTED','REJECTED','CONFLICT'))=0 then 0 else round(count(*) filter (where status in ('APPROVED','CONVERTED'))::numeric * 100 / count(*) filter (where status in ('APPROVED','CONVERTED','REJECTED','CONFLICT')), 1)::float8 end, \
            'conversionRate', case when count(*) filter (where status in ('APPROVED','CONVERTED'))=0 then 0 else round(count(*) filter (where status='CONVERTED')::numeric * 100 / count(*) filter (where status in ('APPROVED','CONVERTED')), 1)::float8 end\
         ) from crm.partner_deal_registrations \
         where company_code=$1 and ($2::bool or submitted_by=$3) and ($4::bool or submitted_by=$3 or (cardinality($5::text[])>0 and (sales_org_code=any($5) or business_unit_code=any($6))))",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id).bind(un).bind(&actor.sales_org_codes).bind(&actor.business_unit_codes)
    .fetch_one(&a.pool).await?;

    let assignments: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('label', k, 'count', c) from (\
            select case when status='ASSIGNED' and accept_by < now() then 'EXPIRED' else status end as k, count(*) as c \
            from crm.partner_lead_assignments \
            where company_code=$1 and ($2::bool or assigned_to=$3) group by 1 order by c desc\
         ) t",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let quotes: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('label', status, 'count', c) from (\
            select status, count(*) as c from crm.partner_quotes \
            where company_code=$1 and ($2::bool or created_by=$3) group by status order by c desc\
         ) t",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let mdf_kpis: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'totalCount', count(*), \
            'requestedKrw', coalesce(sum(coalesce(requested_amount_krw, requested_amount)), 0)::text, \
            'approvedKrw', coalesce(sum(coalesce(requested_amount_krw, requested_amount)) filter (where status in ('APPROVED','CLAIM_SUBMITTED','CLOSED')), 0)::text, \
            'actualSpend', coalesce(sum(actual_spend_amount) filter (where status in ('CLAIM_SUBMITTED','CLOSED')), 0)::text\
         ) from crm.partner_mdf_requests where company_code=$1 and ($2::bool or requester_id=$3)",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_one(&a.pool).await?;

    let mdf_by_status: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('label', status, 'count', c) from (\
            select status, count(*) as c from crm.partner_mdf_requests \
            where company_code=$1 and ($2::bool or requester_id=$3) group by status order by c desc\
         ) t",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let partner_board: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object(\
            'partnerUserId', p.partner_user_id, \
            'partnerName', up.display_name, \
            'tier', p.tier, \
            'regionCode', p.region_code, \
            'quotaKrw', p.annual_quota_krw::text, \
            'dealCount', (select count(*) from crm.partner_deal_registrations d where d.company_code=p.company_code and d.submitted_by=p.partner_user_id), \
            'convertedCount', (select count(*) from crm.partner_deal_registrations d where d.company_code=p.company_code and d.submitted_by=p.partner_user_id and d.status='CONVERTED'), \
            'mdfRequestedKrw', (select coalesce(sum(coalesce(m.requested_amount_krw, m.requested_amount)), 0)::text from crm.partner_mdf_requests m where m.company_code=p.company_code and m.requester_id=p.partner_user_id)\
         ) from crm.partner_profiles p \
         left join crm.user_profiles up on up.company_code=p.company_code and up.user_id=p.partner_user_id \
         where p.company_code=$1 and ($2::bool or p.partner_user_id=$3) \
         order by p.annual_quota_krw desc limit 8",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let recent_deals: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (select d.id, d.prospect_name, d.submitted_by, up.display_name as submitted_by_name, d.status, d.expected_amount::text, d.currency, d.protection_until, d.updated_at \
         from crm.partner_deal_registrations d left join crm.user_profiles up on up.company_code=d.company_code and up.user_id=d.submitted_by \
         where d.company_code=$1 and ($2::bool or d.submitted_by=$3) order by d.updated_at desc limit 6) t",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let recent_rebates: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (select partner_user_id, period, currency, qualifying_sales_amount::text, rebate_rate_pct::text, rebate_amount::text, erp_voucher_no, payout_status \
         from crm.partner_rebate_projections where company_code=$1 and ($2::bool or partner_user_id=$3) order by period desc limit 6) t",
    )
    .bind(&actor.company_code).bind(is_manager).bind(&actor.actor_id)
    .fetch_all(&a.pool).await?;

    let deal_funnel = json!([
        { "stage": "SUBMITTED", "label": "접수/심사 (Submitted)", "count": deal_kpis["submittedDeals"] },
        { "stage": "APPROVED", "label": "승인 (Approved)", "count": deal_kpis["approvedDeals"] },
        { "stage": "CONVERTED", "label": "전환 (Converted)", "count": deal_kpis["convertedDeals"] },
        { "stage": "REJECTED", "label": "반려/충돌", "count": deal_kpis["rejectedDeals"].as_i64().unwrap_or(0) + deal_kpis["conflictDeals"].as_i64().unwrap_or(0) }
    ]);

    out(
        StatusCode::OK,
        json!({
            "kpis": deal_kpis,
            "dealFunnel": deal_funnel,
            "assignments": assignments,
            "quotes": quotes,
            "mdf": {
                "summary": mdf_kpis,
                "byStatus": mdf_by_status,
            },
            "partnerBoard": partner_board,
            "recentDeals": camel(Value::Array(recent_deals)),
            "recentRebates": camel(Value::Array(recent_rebates)),
        }),
    )
}
