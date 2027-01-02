// B2B To-Be Manual Phase 1: KPI 목표·신호등·성취도·연간 추이 및 Sales Meeting 지원 API를 제공한다.
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::Actor,
    db::{audit, new_id, opt_text},
    problem::{problem, ApiResult, Body},
    sales::{out, Q},
    App,
};
use uuid::Uuid;

const MANAGER: &[&str] = &["crm:sales-manager", "crm:admin"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetInput {
    kpi_code: String,
    period: String,
    sales_org_code: Option<String>,
    business_unit_code: Option<String>,
    target_value: f64,
    warn_threshold_pct: Option<f64>,
}

fn signal(actual: f64, target: f64, lower_is_better: bool, warn_pct: f64) -> (&'static str, &'static str) {
    if target <= 0.0 {
        return ("GREEN", "FLAT");
    }
    if lower_is_better {
        if actual <= target { ("GREEN", "UP") }
        else if actual <= target * (2.0 - warn_pct / 100.0) { ("YELLOW", "FLAT") }
        else { ("RED", "DOWN") }
    } else {
        let ratio = (actual / target) * 100.0;
        if ratio >= 100.0 { ("GREEN", "UP") }
        else if ratio >= warn_pct { ("YELLOW", "FLAT") }
        else { ("RED", "DOWN") }
    }
}

pub async fn upsert_target(
    State(a): State<App>,
    actor: Actor,
    Body(d): Body<TargetInput>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    if d.kpi_code.trim().is_empty() || d.period.len() != 7 {
        return Err(problem(400, "Invalid request").detail("kpiCode and period(YYYY-MM) are required"));
    }
    opt_text("salesOrgCode", &d.sales_org_code, 32)?;
    opt_text("businessUnitCode", &d.business_unit_code, 32)?;
    let so = d.sales_org_code.unwrap_or_default();
    let bu = d.business_unit_code.unwrap_or_default();
    let warn = d.warn_threshold_pct.unwrap_or(80.0).clamp(1.0, 99.9);
    let id = new_id();
    let mut tx = a.pool.begin().await?;
    sqlx::query(
        "insert into crm.kpi_targets(id,company_code,kpi_code,period,sales_org_code,business_unit_code,target_value,warn_threshold_pct,updated_by) \
         values($1,$2,$3,$4,$5,$6,$7::numeric,$8::numeric,$9) \
         on conflict (company_code,kpi_code,period,sales_org_code,business_unit_code) do update \
         set target_value=excluded.target_value, warn_threshold_pct=excluded.warn_threshold_pct, updated_by=excluded.updated_by, updated_at=now()",
    )
    .bind(id)
    .bind(&actor.company_code)
    .bind(d.kpi_code.trim())
    .bind(&d.period)
    .bind(&so)
    .bind(&bu)
    .bind(d.target_value)
    .bind(warn)
    .bind(&actor.actor_id)
    .execute(&mut *tx)
    .await?;
    let note = format!("{} {} target={}", d.kpi_code, d.period, d.target_value);
    audit(&mut *tx, &actor, "KPI_TARGET_SET", "KpiTarget", id, Some(&note)).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "kpiCode": d.kpi_code, "period": d.period, "targetValue": d.target_value, "warnThresholdPct": warn }))
}

pub async fn list_targets(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let period = q.get("period").filter(|v| v.len() == 7).cloned();
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from crm.kpi_targets t \
         where t.company_code=$1 and ($2::text is null or t.period=$2) \
         order by t.period desc, t.kpi_code asc",
    )
    .bind(&actor.company_code)
    .bind(&period)
    .fetch_all(&a.pool)
    .await?;
    out(StatusCode::OK, json!({ "items": crate::db::camel(Value::Array(rows)) }))
}

pub async fn delete_target(
    State(a): State<App>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.require(MANAGER)?;
    let mut tx = a.pool.begin().await?;
    let r = sqlx::query("delete from crm.kpi_targets where company_code=$1 and id=$2")
        .bind(&actor.company_code)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(problem(404, "KPI target not found"));
    }
    audit(&mut *tx, &actor, "KPI_TARGET_DELETED", "KpiTarget", id, None).await?;
    tx.commit().await?;
    out(StatusCode::OK, json!({ "deleted": true, "id": id }))
}

pub async fn summary(State(a): State<App>, actor: Actor, q: Q) -> ApiResult<Response> {
    actor.read()?;
    let period = q
        .get("period")
        .filter(|v| v.len() == 7)
        .cloned()
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());

    let leads: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'total', count(*)::float8, \
            'qualified', count(*) filter (where status in ('QUALIFIED','CONVERTED'))::float8, \
            'converted', count(*) filter (where status='CONVERTED')::float8\
         ) from crm.leads where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let opps: Value = sqlx::query_scalar(
        "select jsonb_build_object(\
            'total', count(*)::float8, \
            'won', count(*) filter (where status='WON')::float8, \
            'lost', count(*) filter (where status='LOST')::float8, \
            'amountKrw', coalesce(sum(coalesce(expected_amount_krw, expected_amount)), 0)::float8\
         ) from crm.opportunities where company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let avg_stage_days: f64 = sqlx::query_scalar(
        "select coalesce(avg(extract(epoch from (h.changed_at - prev.changed_at)) / 86400.0), 0)::float8 \
         from crm.opportunity_stage_history h \
         join lateral (select changed_at from crm.opportunity_stage_history p where p.opportunity_id=h.opportunity_id and p.changed_at < h.changed_at order by p.changed_at desc limit 1) prev on true \
         where h.company_code=$1",
    )
    .bind(&actor.company_code)
    .fetch_one(&a.pool)
    .await?;

    let lead_total = leads["total"].as_f64().unwrap_or(0.0);
    let lead_qual = leads["qualified"].as_f64().unwrap_or(0.0);
    let lead_conv = leads["converted"].as_f64().unwrap_or(0.0);
    let opp_total = opps["total"].as_f64().unwrap_or(0.0);
    let opp_won = opps["won"].as_f64().unwrap_or(0.0);
    let opp_lost = opps["lost"].as_f64().unwrap_or(0.0);
    let opp_amt = opps["amountKrw"].as_f64().unwrap_or(0.0);

    let qual_rate = if lead_total > 0.0 { ((lead_qual / lead_total) * 1000.0).round() / 10.0 } else { 0.0 };
    let conv_rate = if lead_qual > 0.0 { ((lead_conv / lead_qual) * 1000.0).round() / 10.0 } else { 0.0 };
    let win_rate = if opp_won + opp_lost > 0.0 { ((opp_won / (opp_won + opp_lost)) * 1000.0).round() / 10.0 } else { 0.0 };

    // Target 조회
    let targets: Vec<(String, f64, f64)> = sqlx::query_as(
        "select kpi_code, target_value::float8, warn_threshold_pct::float8 from crm.kpi_targets where company_code=$1 and period=$2 and sales_org_code='' and business_unit_code=''",
    )
    .bind(&actor.company_code)
    .bind(&period)
    .fetch_all(&a.pool)
    .await?;

    let find_target = |code: &str, default_val: f64| -> (f64, f64) {
        targets.iter().find(|(c, _, _)| c == code).map(|(_, t, w)| (*t, *w)).unwrap_or((default_val, 80.0))
    };

    let defs = [
        ("LEAD_CREATED_CNT", "생성 Lead 건수", lead_total, 20.0, false, "건"),
        ("LEAD_QUAL_RATE", "Lead 평가 비율", qual_rate, 60.0, false, "%"),
        ("LEAD_CONV_RATE", "Lead 전환 비율", conv_rate, 50.0, false, "%"),
        ("OPP_CREATED_CNT", "신규 Opportunity 건수", opp_total, 15.0, false, "건"),
        ("OPP_CREATED_AMT", "Opportunity 규모(KRW)", opp_amt, 100_000_000.0, false, "원"),
        ("WIN_RATE", "수주 성공률 (Win Rate)", win_rate, 40.0, false, "%"),
        ("STAGE_LEAD_TIME", "Stage 평균 체류일", (avg_stage_days * 10.0).round() / 10.0, 14.0, true, "일"),
    ];

    let items: Vec<Value> = defs
        .iter()
        .map(|(code, label, actual, def_t, lower, unit)| {
            let (target, warn) = find_target(code, *def_t);
            let (status, trend) = signal(*actual, target, *lower, warn);
            json!({
                "kpiCode": code,
                "label": label,
                "actual": actual,
                "target": target,
                "unit": unit,
                "status": status,
                "trend": trend,
                "period": period,
            })
        })
        .collect();

    out(StatusCode::OK, json!({ "period": period, "items": items }))
}

pub async fn trend(
    State(a): State<App>,
    actor: Actor,
    Path(kpi_code): Path<String>,
    q: Q,
) -> ApiResult<Response> {
    actor.read()?;
    let year: i32 = q.get("year").and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        Utc::now().format("%Y").to_string().parse().unwrap_or(2027)
    });
    let sql = match kpi_code.as_str() {
        "LEAD_CREATED_CNT" => "select extract(month from created_at)::int as m, count(*)::float8 as v from crm.leads where company_code=$1 and extract(year from created_at)::int=$2 group by 1",
        "OPP_CREATED_CNT" => "select extract(month from created_at)::int as m, count(*)::float8 as v from crm.opportunities where company_code=$1 and extract(year from created_at)::int=$2 group by 1",
        "OPP_CREATED_AMT" => "select extract(month from created_at)::int as m, coalesce(sum(coalesce(expected_amount_krw, expected_amount)),0)::float8 as v from crm.opportunities where company_code=$1 and extract(year from created_at)::int=$2 group by 1",
        _ => "select extract(month from created_at)::int as m, count(*)::float8 as v from crm.opportunities where company_code=$1 and extract(year from created_at)::int=$2 group by 1",
    };
    let rows: Vec<(i32, f64)> = sqlx::query_as(sql)
        .bind(&actor.company_code)
        .bind(year)
        .fetch_all(&a.pool)
        .await?;
    let targets: Vec<(String, f64)> = sqlx::query_as(
        "select period, target_value::float8 from crm.kpi_targets where company_code=$1 and kpi_code=$2 and period like $3",
    )
    .bind(&actor.company_code)
    .bind(&kpi_code)
    .bind(format!("{year}-%"))
    .fetch_all(&a.pool)
    .await?;
    let months: Vec<Value> = (1..=12)
        .map(|m| {
            let p = format!("{year}-{m:02}");
            let actual = rows.iter().find(|(rm, _)| *rm == m).map(|(_, v)| *v).unwrap_or(0.0);
            let target = targets.iter().find(|(tp, _)| tp == &p).map(|(_, v)| *v).unwrap_or(0.0);
            json!({ "month": m, "period": p, "actual": actual, "target": target })
        })
        .collect();
    out(StatusCode::OK, json!({ "kpiCode": kpi_code, "year": year, "months": months }))
}

/// Sales 관리 Meeting 지원 데이터 (Deal Class A/B/C 분류, Stage별 Volume/Lead Time/이관율, Top 10).
pub async fn sales_meeting(State(a): State<App>, actor: Actor) -> ApiResult<Response> {
    actor.read()?;
    let stages: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object(\
            'stage', stage::text, \
            'count', count(*), \
            'amountKrw', coalesce(sum(coalesce(expected_amount_krw, expected_amount)), 0)::text, \
            'classA', count(*) filter (where coalesce(expected_amount_krw, expected_amount) >= 140000000), \
            'classB', count(*) filter (where coalesce(expected_amount_krw, expected_amount) >= 14000000 and coalesce(expected_amount_krw, expected_amount) < 140000000), \
            'classC', count(*) filter (where coalesce(expected_amount_krw, expected_amount) < 14000000)\
         ) from crm.opportunities where company_code=$1 group by stage \
         order by case stage::text when 'OPEN' then 1 when 'DISCOVERY' then 2 when 'PROPOSAL' then 3 when 'NEGOTIATION' then 4 when 'WON' then 5 else 6 end",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    let top_deals: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (\
            select o.id, o.name, o.stage::text, o.status::text, o.expected_amount_krw::text, o.expected_amount::text, o.currency, o.probability, \
                   case when coalesce(o.expected_amount_krw, o.expected_amount) >= 140000000 then 'A' \
                        when coalesce(o.expected_amount_krw, o.expected_amount) >= 14000000 then 'B' else 'C' end as deal_class, \
                   up.display_name as owner_name, o.owner_id \
            from crm.opportunities o \
            left join crm.user_profiles up on up.company_code=o.company_code and up.user_id=o.owner_id \
            where o.company_code=$1 and o.status='OPEN' \
            order by coalesce(o.expected_amount_krw, o.expected_amount) desc nulls last limit 10\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    let win_loss: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('status', k, 'code', c, 'count', n) from (\
            select status::text as k, coalesce(nullif(close_reason_code, ''), 'UNSPECIFIED') as c, count(*) as n \
            from crm.opportunities where company_code=$1 and status in ('WON','LOST') \
            group by 1, 2 order by n desc limit 14\
         ) t",
    )
    .bind(&actor.company_code)
    .fetch_all(&a.pool)
    .await?;

    out(
        StatusCode::OK,
        json!({
            "stages": stages,
            "topDeals": crate::db::camel(Value::Array(top_deals)),
            "winLoss": win_loss,
        }),
    )
}
