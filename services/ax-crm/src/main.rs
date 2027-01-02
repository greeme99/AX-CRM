// AX-CRM Rust 서비스 진입점: 설정, 스키마 마이그레이션, API(4060)·포털(3003) 라우팅을 구성한다.
mod account;
mod activity;
mod agreement;
mod approval;
mod auth;
mod daily_report;
mod dashboard;
mod db;
mod forecast;
mod fx;
mod idempotency;
mod integration;
mod kpi;
mod mdf;
mod mdm;
mod partner_ext;
mod policy;
mod playbook;
mod prm;
mod problem;
mod report;
mod routing;
mod sales;
mod service;

use std::{env, net::SocketAddr, sync::Arc};

use axum::{
    http::{header, HeaderName, HeaderValue, Method},
    middleware,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use serde_json::json;
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower_http::{
    cors::CorsLayer, services::ServeDir, set_header::SetResponseHeaderLayer, trace::TraceLayer,
};

pub struct Cfg {
    pub port: u16,
    pub web_port: u16,
    pub issuer: String,
    pub audience: Option<String>,
    pub ai_mock: bool,
    pub outbox_transport: String,
    pub relay_interval_ms: u64,
    pub event_relay_map: integration::RelayMap,
    pub archive: Option<integration::ArchiveCfg>,
    pub internal_event_secret: Option<String>,
    pub cors_origins: Vec<String>,
    pub portal_dir: String,
}

#[derive(Clone)]
pub struct App {
    pub cfg: Arc<Cfg>,
    pub pool: PgPool,
    pub http: reqwest::Client,
    pub jwks: auth::JwksCache,
}

fn var(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn port(key: &str, default: u16) -> u16 {
    var(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}

impl Cfg {
    fn from_env() -> Result<Self, String> {
        let archive = match (
            var("ARCHIVE_URL"),
            var("ARCHIVE_TOKEN_URL"),
            var("ARCHIVE_CLIENT_ID"),
            var("ARCHIVE_CLIENT_SECRET"),
        ) {
            (Some(url), Some(token_url), Some(client_id), Some(client_secret)) => {
                Some(integration::ArchiveCfg {
                    url,
                    token_url,
                    client_id,
                    client_secret,
                })
            }
            _ => None,
        };
        let event_relay_map = var("EVENT_RELAY_MAP")
            .map(|raw| integration::parse_relay_map(&raw))
            .transpose()?
            .unwrap_or_default();
        Ok(Cfg {
            port: port("PORT", 4060),
            web_port: port("WEB_PORT", 3003),
            issuer: var("OIDC_ISSUER")
                .unwrap_or_else(|| "http://localhost:8081/realms/ax-enterprise".into()),
            audience: var("OIDC_AUDIENCE"),
            ai_mock: var("AI_MODE").as_deref().unwrap_or("mock") == "mock",
            outbox_transport: var("OUTBOX_TRANSPORT").unwrap_or_else(|| "log".into()),
            relay_interval_ms: var("OUTBOX_RELAY_INTERVAL_MS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(2000)
                .max(500),
            event_relay_map,
            archive,
            internal_event_secret: var("INTERNAL_EVENT_SECRET"),
            cors_origins: var("CORS_ORIGINS")
                .unwrap_or_else(|| "http://localhost:3003,http://localhost:3010".into())
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
            portal_dir: var("PORTAL_DIR")
                .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../portal").into()),
        })
    }

    /// 운영(APP_ENV=production)에서는 audience 검증 없이 기동하지 않는다.
    fn validate(&self, app_env: Option<&str>) -> Result<(), String> {
        if app_env == Some("production") && self.audience.is_none() {
            return Err("OIDC_AUDIENCE is required in production".into());
        }
        Ok(())
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "service": "crm" }))
}

async fn ready(
    axum::extract::State(a): axum::extract::State<App>,
) -> Result<Json<serde_json::Value>, problem::Problem> {
    sqlx::query("select 1")
        .execute(&a.pool)
        .await
        .map_err(|_| problem::problem(503, "Database unavailable"))?;
    Ok(Json(json!({ "status": "ready", "service": "crm" })))
}

fn api(app: App) -> Router {
    use integration as i;
    use sales as s;
    use service as v;
    let protected = Router::new()
        .route("/accounts/:customer", get(account::get))
        .route("/accounts/:customer/roles", patch(account::update_roles))
        .route(
            "/accounts/hierarchy",
            get(account::list).post(account::create),
        )
        .route("/accounts/hierarchy/:id", patch(account::update))
        .route(
            "/accounts/hierarchy/:customer/descendants",
            get(account::descendants),
        )
        .route("/leads", get(s::list_leads).post(s::create_lead))
        .route("/leads/:id", get(s::get_lead).patch(s::update_lead))
        .route("/leads/:id/qualify", post(s::qualify_lead))
        .route("/leads/:id/convert", post(s::convert_lead))
        .route("/leads/:id/auto-route", post(routing::auto_route_lead))
        .route("/leads/:id/bant", post(activity::evaluate_bant))
        .route(
            "/lead-routing-rules",
            get(routing::list_rules).post(routing::create_rule),
        )
        .route("/lead-routing-rules/:id", patch(routing::update_rule))
        .route(
            "/daily-reports",
            get(daily_report::list_reports).post(daily_report::create_report),
        )
        .route("/daily-reports/:id", patch(daily_report::update_report))
        .route(
            "/daily-reports/:id/submit",
            post(daily_report::submit_report),
        )
        .route(
            "/daily-reports/:id/review",
            post(daily_report::review_report),
        )
        .route(
            "/partner/mdf-requests",
            get(mdf::list_mdf).post(mdf::create_mdf),
        )
        .route("/partner/mdf-requests/:id/submit", post(mdf::submit_mdf))
        .route("/partner/mdf-requests/:id/review", post(mdf::review_mdf))
        .route("/partner/mdf-requests/:id/claim", post(mdf::claim_mdf))
        .route("/partner/mdf-requests/:id/close", post(mdf::close_mdf))
        .route("/exchange-rates", get(fx::list))
        .route("/exchange-rates/import", post(fx::import_rates))
        .route("/exchange-rates/sync-erp", post(fx::sync_erp))
        .route("/exchange-rates/:currency/:rateDate", put(fx::put))
        .route(
            "/sales-forecasts",
            get(forecast::list).post(forecast::create),
        )
        .route("/sales-forecasts/summary", get(forecast::summary))
        .route("/sales-forecasts/:id/revisions", get(forecast::revisions))
        .route("/sales-forecasts/:id", get(forecast::get))
        .route("/sales-forecasts/:id/supersede", post(forecast::supersede))
        .route("/sales-forecasts/:id/submit", post(forecast::submit))
        .route(
            "/opportunities",
            get(s::list_opportunities).post(s::create_opportunity),
        )
        .route(
            "/opportunities/:id",
            get(s::get_opportunity).patch(s::update_opportunity),
        )
        .route("/opportunities/:id/stage", post(s::change_stage))
        .route("/opportunities/:id/handoff", post(s::request_handoff))
        .route(
            "/opportunities/:id/activities",
            get(activity::list_activities),
        )
        .route(
            "/opportunities/:id/activities/:activityId/complete",
            post(activity::complete_activity),
        )
        .route("/my-tasks", get(activity::my_tasks))
        .route("/kpis/summary", get(kpi::summary))
        .route("/kpis/targets", get(kpi::list_targets).put(kpi::upsert_target))
        .route("/kpis/targets/:id", delete(kpi::delete_target))
        .route("/kpis/:code/trend", get(kpi::trend))
        .route("/sales-meeting", get(kpi::sales_meeting))
        .route(
            "/win-loss-codes",
            get(report::win_loss_codes).put(report::upsert_win_loss_code),
        )
        .route("/win-loss-codes/:id", delete(report::delete_win_loss_code))
        .route(
            "/stage-templates",
            get(activity::list_templates).put(activity::upsert_template),
        )
        .route("/stage-templates/:id", delete(activity::delete_template))
        .route(
            "/reports",
            get(report::list_reports).post(report::generate_report),
        )
        .route("/reports/:id", patch(report::update_report))
        .route("/reports/:id/publish", post(report::publish_report))
        .route("/pipelines", get(s::list_pipelines))
        .route("/me/playbook-progress", get(playbook::get).patch(playbook::patch))
        .route("/dashboards/pipeline", get(s::pipeline_dashboard))
        .route("/dashboards/executive", get(v::executive_summary))
        .route("/dashboards/crm-overview", get(dashboard::crm_overview))
        .route("/dashboards/prm-overview", get(dashboard::prm_overview))
        .route("/mdm/quality", get(mdm::quality_summary))
        .route("/mdm/duplicates", get(mdm::duplicates))
        .route("/mdm/contacts/merge", post(mdm::merge_contacts))
        .route("/contacts", get(s::list_contacts).post(s::create_contact))
        .route(
            "/contacts/:id",
            get(s::get_contact).patch(s::update_contact),
        )
        .route(
            "/interactions",
            get(s::list_interactions).post(s::create_interaction),
        )
        .route("/accounts", get(s::list_accounts))
        .route("/accounts/:customer/timeline", get(s::timeline))
        .route("/items", get(s::list_items))
        .route(
            "/service-requests",
            get(v::list_requests).post(v::create_request),
        )
        .route("/service-requests/summary", get(v::requests_summary))
        .route("/service-requests/:id", get(v::get_request))
        .route("/service-requests/:id/sla-events", get(v::list_sla_events))
        .route("/service-requests/:id/assign", post(v::assign_request))
        .route(
            "/service-requests/:id/status",
            post(v::change_request_status),
        )
        .route("/service-requests/:id/resolve", post(v::resolve_request))
        .route("/service-requests/:id/close", post(v::close_request))
        .route(
            "/customer-claims",
            get(v::list_claims).post(v::create_claim),
        )
        .route("/customer-claims/summary", get(v::claims_summary))
        .route("/customer-claims/:id", get(v::get_claim))
        .route("/customer-claims/:id/triage", post(v::triage_claim))
        .route("/customer-claims/:id/refer-to-qms", post(v::refer_claim))
        .route("/customer-claims/:id/close", post(v::close_claim))
        .route("/insights", get(v::list_insights))
        .route("/insights/generate", post(v::generate_insights))
        .route("/insights/:id/accept", post(v::accept_insight))
        .route("/insights/:id/reject", post(v::reject_insight))
        .route(
            "/sales-agreements",
            get(agreement::list_agreements).post(agreement::create_agreement),
        )
        .route(
            "/sales-agreements/:id/variance",
            get(agreement::agreement_variance),
        )
        .route(
            "/sales-agreements/:id/:action",
            post(agreement::transition_agreement),
        )
        .route(
            "/approvals",
            get(approval::list_approvals).post(approval::create_approval),
        )
        .route("/approvals/:id/submit", post(approval::submit_approval))
        .route("/approvals/:id/review", post(approval::review_approval))
        .route(
            "/partner/profiles",
            get(partner_ext::list_profiles).put(partner_ext::upsert_profile),
        )
        .route("/partner/rebates", get(partner_ext::list_rebates))
        .route("/partner/rebates/sync", post(partner_ext::sync_rebate))
        .route(
            "/partner/deal-registrations",
            get(prm::list).post(prm::create),
        )
        .route("/partner/deal-registrations/:id/review", post(prm::review))
        .route(
            "/partner/deal-registrations/:id/convert",
            post(prm::convert),
        )
        .route("/partner/metrics", get(prm::metrics))
        .route("/partner/lead-assignments", get(prm::my_lead_assignments))
        .route(
            "/partner/lead-assignments/managed",
            get(prm::managed_lead_assignments),
        )
        .route("/partner/leads/:id/assign", post(prm::assign_lead))
        .route(
            "/partner/leads/:leadId/assignments",
            get(prm::list_lead_assignments),
        )
        .route(
            "/partner/leads/:leadId/assignments/:assignmentId/accept",
            post(prm::accept_lead_assignment),
        )
        .route(
            "/partner/leads/:leadId/assignments/:assignmentId/decline",
            post(prm::decline_lead_assignment),
        )
        .route(
            "/partner/opportunities/:opportunityId/quotes",
            get(prm::list_quotes).post(prm::create_quote),
        )
        .route("/partner/quotes", get(prm::list_quotes_by_status))
        .route(
            "/partner/quotes/:id",
            get(prm::get_quote).patch(prm::update_quote),
        )
        .route("/partner/quotes/:id/history", get(prm::quote_history))
        .route("/partner/quotes/:id/submit", post(prm::submit_quote))
        .route("/partner/quotes/:id/review", post(prm::review_quote))
        .route(
            "/partner/quotes/:id/handoff",
            post(prm::request_quote_handoff),
        )
        .route(
            "/partner/handoffs/:correlationId",
            get(prm::get_handoff_by_correlation),
        )
        .route("/partner/handoffs/summary", get(prm::handoff_summary))
        .route("/partner/handoffs", get(prm::list_handoffs))
        .route("/internal/outbox/relay", post(i::relay))
        // 레이어는 아래에서 위로 감싼다: 인증(바깥) → 멱등성(안쪽, Actor 필요).
        .route_layer(middleware::from_fn_with_state(
            app.clone(),
            idempotency::idempotency,
        ))
        .route_layer(middleware::from_fn_with_state(
            app.clone(),
            auth::authenticate,
        ));
    let internal_events = Router::new()
        .route("/internal/events", post(i::consume))
        .route_layer(middleware::from_fn_with_state(
            app.clone(),
            auth::authenticate_internal_or_jwt,
        ));
    let public = Router::new()
        .route("/health", get(health))
        .route("/health/ready", get(ready));
    Router::new()
        .nest("/api/v1", public.merge(internal_events).merge(protected))
        .with_state(app)
}

fn cors(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins.iter().filter_map(|o| o.parse().ok()).collect();
    CorsLayer::new()
        .allow_origin(allowed)
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("idempotency-key"),
            HeaderName::from_static("if-match-version"),
            HeaderName::from_static("x-trace-id"),
        ])
}

/// URL 문자열을 출처(scheme://host[:port])로 정규화한다. 헤더 주입을 막기 위해 파싱 실패 값은 버린다.
fn origin(url: &str) -> Option<String> {
    reqwest::Url::parse(url)
        .ok()
        .map(|u| u.origin().ascii_serialization())
        .filter(|o| o != "null")
}

/// 포털 CSP. ax-common.js(포털 출처)와 Keycloak 토큰·userinfo 호출만 허용한다.
fn csp(issuer: &str, origins: &[String]) -> String {
    let mut portals: Vec<String> = origins.iter().filter_map(|o| origin(o)).collect();
    portals.dedup();
    let portals = portals.iter().map(|o| format!(" {o}")).collect::<String>();
    let idp = origin(issuer).map(|o| format!(" {o}")).unwrap_or_default();
    format!(
        "default-src 'self'; script-src 'self'{portals}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
connect-src 'self'{idp}{portals}; frame-ancestors 'self'; object-src 'none'; base-uri 'self'"
    )
}

async fn serve(router: Router, port: u16) -> std::io::Result<()> {
    // 로컬 개발 표준: 루프백에만 바인딩한다.
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    tracing::info!(port, "listening");
    axum::serve(listener, router).await
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ax_crm=info,tower_http=info".into()),
        )
        .init();
    let cfg = Arc::new(Cfg::from_env()?);
    cfg.validate(var("APP_ENV").as_deref())?;
    let url = var("DATABASE_URL").ok_or("DATABASE_URL is required")?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&url)
        .await?;
    // 같은 axedp DB를 쓰는 다른 모듈의 마이그레이션 이력은 무시한다.
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.set_ignore_missing(true);
    migrator.run(&pool).await?;

    if cfg.audience.is_none() {
        tracing::warn!("OIDC_AUDIENCE 미설정: 같은 realm의 다른 클라이언트 토큰도 허용된다. 운영에서는 설정해야 한다");
    }
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let app = App {
        cfg: cfg.clone(),
        pool,
        http,
        jwks: auth::JwksCache::default(),
    };
    integration::spawn_archive_relay(app.clone());
    integration::spawn_event_relay(app.clone());

    let trace = TraceLayer::new_for_http();
    let api_router = api(app.clone())
        .layer(cors(&cfg.cors_origins))
        .layer(trace.clone());
    // 포털은 같은 출처(3003)에서 API를 호출하므로 CORS가 필요 없다.
    let web_router = api(app)
        .route(
            "/",
            get(|| async { axum::response::Redirect::temporary("/crm.html") }),
        )
        .fallback_service(ServeDir::new(&cfg.portal_dir).append_index_html_on_directories(true))
        // ponytail: style-src는 crm.html·ax-common.js 인라인 스타일 때문에 'unsafe-inline' 허용, 인라인 스타일 제거 후 nonce로 좁힌다
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_str(&csp(&cfg.issuer, &cfg.cors_origins))?,
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(trace);
    tokio::try_join!(serve(api_router, cfg.port), serve(web_router, cfg.web_port))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ports_are_defaults() {
        assert_eq!(port("AX_CRM_TEST_UNSET_PORT", 4060), 4060);
        assert_eq!(port("AX_CRM_TEST_UNSET_WEB_PORT", 3003), 3003);
    }

    fn cfg(audience: Option<&str>) -> Cfg {
        Cfg {
            port: 4060,
            web_port: 3003,
            issuer: "http://localhost:8081/realms/ax-enterprise".into(),
            audience: audience.map(str::to_owned),
            ai_mock: true,
            outbox_transport: "log".into(),
            relay_interval_ms: 2000,
            event_relay_map: Default::default(),
            archive: None,
            internal_event_secret: None,
            cors_origins: vec![],
            portal_dir: ".".into(),
        }
    }

    #[test]
    fn cfg_requires_audience_in_production() {
        assert_eq!(
            cfg(None).validate(Some("production")),
            Err("OIDC_AUDIENCE is required in production".into())
        );
        assert!(cfg(Some("ax-crm-api")).validate(Some("production")).is_ok());
    }

    #[test]
    fn cfg_allows_missing_audience_outside_production() {
        assert!(cfg(None).validate(None).is_ok());
        assert!(cfg(None).validate(Some("development")).is_ok());
    }

    #[test]
    fn csp_allows_self_issuer_and_portal_origins_only() {
        let origins = vec![
            "http://localhost:3003".to_owned(),
            "http://localhost:3010/".to_owned(),
            "bad; script-src *".to_owned(),
        ];
        let policy = csp("http://localhost:8081/realms/ax-enterprise", &origins);
        assert_eq!(
            policy,
            "default-src 'self'; script-src 'self' http://localhost:3003 http://localhost:3010; style-src 'self' 'unsafe-inline'; \
img-src 'self' data:; connect-src 'self' http://localhost:8081 http://localhost:3003 http://localhost:3010; \
frame-ancestors 'self'; object-src 'none'; base-uri 'self'"
        );
        assert!(HeaderValue::from_str(&policy).is_ok());
    }

    #[test]
    fn cors_accepts_only_listed_origins() {
        let _ = cors(&["http://localhost:3003".into(), "not a header\n".into()]);
    }
}
