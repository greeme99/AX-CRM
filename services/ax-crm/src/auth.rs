// Keycloak JWKS로 Bearer JWT를 검증하고 CRM 회사 경계·업무 역할을 판정한다.
use std::sync::Arc;

use axum::{
    async_trait,
    extract::{FromRequestParts, Request, State},
    http::request::Parts,
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::{problem::{problem, ApiResult, Problem}, App};

#[derive(Clone, Default)]
pub struct JwksCache(Arc<RwLock<Option<JwkSet>>>, Arc<RwLock<Option<std::time::Instant>>>);

impl JwksCache {
    async fn fetch(&self, http: &reqwest::Client, issuer: &str) -> Result<JwkSet, &'static str> {
        // 알 수 없는 kid로 Keycloak을 반복 호출하지 않도록 재조회 간격을 둔다.
        {
            let mut last = self.1.write().await;
            if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(30)) && self.0.read().await.is_some() {
                return Err("JWKS refetch throttled");
            }
            *last = Some(std::time::Instant::now());
        }
        let set = http
            .get(format!("{issuer}/protocol/openid-connect/certs"))
            .send()
            .await
            .map_err(|_| "JWKS request failed")?
            .error_for_status()
            .map_err(|_| "JWKS response failed")?
            .json::<JwkSet>()
            .await
            .map_err(|_| "invalid JWKS")?;
        *self.0.write().await = Some(set.clone());
        Ok(set)
    }

    /// 캐시에 없는 kid면 키 교체로 보고 한 번만 다시 받는다.
    async fn key_for(&self, http: &reqwest::Client, issuer: &str, kid: &str) -> Result<DecodingKey, &'static str> {
        let cached = self.0.read().await.clone();
        let set = match cached {
            Some(set) if set.find(kid).is_some() => set,
            _ => self.fetch(http, issuer).await?,
        };
        DecodingKey::from_jwk(set.find(kid).ok_or("unknown kid")?).map_err(|_| "invalid key")
    }
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    company_code: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    sales_org_codes: Vec<String>,
    #[serde(default)]
    business_unit_codes: Vec<String>,
    name: Option<String>,
    preferred_username: Option<String>,
    email: Option<String>,
}

/// 요청 행위자. 업무 데이터는 항상 `company_code` 경계 안에서만 다룬다.
#[derive(Clone, Debug)]
pub struct Actor {
    pub actor_id: String,
    pub company_code: String,
    pub roles: Vec<String>,
    pub sales_org_codes: Vec<String>,
    pub business_unit_codes: Vec<String>,
    pub trace_id: Option<String>,
}

const LEVELS: [&str; 4] = ["viewer", "operator", "supervisor", "admin"];

impl Actor {
    pub fn unrestricted_scope(&self) -> bool {
        self.has_role("platform:executive") || self.has_role("crm:admin")
    }

    /// 범위가 없는 일반 토큰은 전사 조회로 승격되지 않는다.
    pub fn has_data_scope(&self, sales_org_code: Option<&str>, business_unit_code: Option<&str>) -> bool {
        self.unrestricted_scope()
            || (sales_org_code.is_some_and(|v| self.sales_org_codes.iter().any(|allowed| allowed == v))
                || business_unit_code.is_some_and(|v| self.business_unit_codes.iter().any(|allowed| allowed == v)))
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role || r == "platform:admin")
    }

    fn at_least(&self, level: &str) -> bool {
        let min = LEVELS.iter().position(|l| *l == level).unwrap_or(0);
        LEVELS[min..].iter().any(|l| self.has_role(&format!("crm:{l}")))
    }

    /// 지정 업무 역할 중 하나가 필요한 Operation.
    pub fn require(&self, roles: &[&str]) -> ApiResult<()> {
        if roles.iter().any(|r| self.has_role(r)) {
            Ok(())
        } else {
            Err(problem(403, "Forbidden").detail(format!("{} role is required", roles.join(" or "))))
        }
    }

    /// 역할 지정이 없는 조회. CRM 업무 역할 또는 crm:viewer 이상.
    pub fn read(&self) -> ApiResult<()> {
        if self.roles.iter().any(|r| r.starts_with("crm:")) || self.at_least("viewer") {
            Ok(())
        } else {
            Err(problem(403, "Forbidden").detail("crm:viewer role or higher is required"))
        }
    }

    /// 역할 지정이 없는 쓰기. crm:operator 이상.
    pub fn write(&self) -> ApiResult<()> {
        if self.at_least("operator") {
            Ok(())
        } else {
            Err(problem(403, "Forbidden").detail("crm:operator role or higher is required"))
        }
    }
}

#[async_trait]
impl<S: Send + Sync> FromRequestParts<S> for Actor {
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts.extensions.get::<Actor>().cloned().ok_or_else(|| problem(401, "Unauthorized"))
    }
}

fn verify(token: &str, key: &DecodingKey, issuer: &str, audience: Option<&str>) -> Result<Claims, &'static str> {
    let mut v = Validation::new(Algorithm::RS256);
    v.set_issuer(&[issuer]);
    match audience {
        Some(aud) => v.set_audience(&[aud]),
        None => v.validate_aud = false,
    }
    v.set_required_spec_claims(&["exp", "iss", "sub"]);
    let claims = decode::<Claims>(token, key, &v).map_err(|_| "verification failed")?.claims;
    if claims.company_code.is_empty() || claims.sub.is_empty() {
        return Err("missing sub or company_code");
    }
    Ok(claims)
}

/// 인증만 수행한다. 인가는 각 핸들러가 `Actor::require/read/write`로 분리 확인한다.
pub async fn authenticate(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let token = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::to_owned);
    let result = async {
        let token = token.ok_or("missing bearer token")?;
        let kid = decode_header(&token).map_err(|_| "invalid header")?.kid.ok_or("missing kid")?;
        let key = app.jwks.key_for(&app.http, &app.cfg.issuer, &kid).await?;
        verify(&token, &key, &app.cfg.issuer, app.cfg.audience.as_deref())
    }
    .await;
    match result {
        Ok(claims) => {
            let display_name = claims
                .name
                .as_deref()
                .filter(|v| !v.trim().is_empty())
                .or_else(|| claims.preferred_username.as_deref().filter(|v| !v.trim().is_empty()))
                .or_else(|| claims.email.as_deref().filter(|v| !v.trim().is_empty()))
                .map(|v| v.trim().chars().take(200).collect::<String>());
            if display_name.is_some() || claims.email.is_some() {
                let email = claims.email.as_deref().map(|v| v.trim().chars().take(320).collect::<String>());
                let _ = sqlx::query(
                    "insert into crm.user_profiles(company_code,user_id,display_name,email,updated_at) values($1,$2,$3,$4,now()) \
                     on conflict (company_code,user_id) do update set display_name=coalesce(excluded.display_name,crm.user_profiles.display_name), \
                     email=coalesce(excluded.email,crm.user_profiles.email), updated_at=now() \
                     where crm.user_profiles.display_name is distinct from excluded.display_name or crm.user_profiles.email is distinct from excluded.email",
                )
                .bind(&claims.company_code)
                .bind(&claims.sub)
                .bind(&display_name)
                .bind(&email)
                .execute(&app.pool)
                .await;
            }
            let trace_id = req.headers().get("x-trace-id").and_then(|h| h.to_str().ok()).map(|s| s.chars().take(100).collect());
            req.extensions_mut().insert(Actor {
                actor_id: claims.sub,
                company_code: claims.company_code,
                roles: claims.roles.into_iter().filter(|r| r.contains(':')).collect(),
                sales_org_codes: claims.sales_org_codes.into_iter().filter(|v| !v.is_empty()).collect(),
                business_unit_codes: claims.business_unit_codes.into_iter().filter(|v| !v.is_empty()).collect(),
                trace_id,
            });
            next.run(req).await
        }
        Err(reason) => {
            tracing::debug!(reason, "authentication rejected");
            problem(401, "Unauthorized").detail("valid Bearer JWT required").into_response()
        }
    }
}

/// 내부 이벤트 수신 전용 인증: Bearer JWT가 있으면 OIDC 검증, 없고 INTERNAL_EVENT_SECRET이 일치하면 내부 릴레이 주체(platform:admin)로 인가한다(ADR-025).
fn secret_matches(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub async fn authenticate_internal_or_jwt(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let has_bearer = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| h.starts_with("Bearer "));
    if !has_bearer {
        if let (Some(expected), Some(provided)) = (
            app.cfg.internal_event_secret.as_deref(),
            req.headers().get("x-internal-event-secret").and_then(|h| h.to_str().ok()),
        ) {
            if secret_matches(expected, provided) {
                let trace_id = req.headers().get("x-trace-id").and_then(|h| h.to_str().ok()).map(|s| s.chars().take(100).collect());
                req.extensions_mut().insert(Actor {
                    actor_id: "svc-internal-relay".into(),
                    company_code: "*".into(),
                    roles: vec!["platform:admin".into(), "crm:admin".into()],
                    sales_org_codes: vec![],
                    business_unit_codes: vec![],
                    trace_id,
                });
                return next.run(req).await;
            }
        }
    }
    authenticate(State(app), req, next).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_event_secret_comparison() {
        assert!(secret_matches("ax-internal-dev-secret", "ax-internal-dev-secret"));
        assert!(!secret_matches("ax-internal-dev-secret", "wrong-secret"));
        assert!(!secret_matches("", ""));
    }

    fn actor(roles: &[&str]) -> Actor {
        Actor { actor_id: "u".into(), company_code: "1000".into(), roles: roles.iter().map(|r| r.to_string()).collect(), sales_org_codes: vec![], business_unit_codes: vec![], trace_id: None }
    }

    #[test]
    fn exact_roles_and_platform_admin() {
        assert!(actor(&["crm:sales-manager"]).require(&["crm:sales-manager"]).is_ok());
        assert!(actor(&["crm:sales-representative"]).require(&["crm:sales-manager"]).is_err());
        assert!(actor(&["platform:admin"]).require(&["crm:service-manager"]).is_ok());
    }

    #[test]
    fn default_read_write_levels() {
        assert!(actor(&["crm:service-agent"]).read().is_ok());
        assert!(actor(&["mes:admin"]).read().is_err());
        assert!(actor(&["crm:viewer"]).write().is_err());
        assert!(actor(&["crm:supervisor"]).write().is_ok());
        assert!(actor(&["crm:sales-manager"]).write().is_err());
    }

    #[test]
    fn claims_without_company_code_are_rejected() {
        // 역직렬화 실패는 verify()에서 Err → authenticate()에서 401이 된다.
        let missing = serde_json::json!({ "sub": "u", "roles": ["crm:viewer"], "exp": 1, "iss": "x" });
        assert!(serde_json::from_value::<Claims>(missing).is_err());
        let present = serde_json::json!({ "sub": "u", "company_code": "1000" });
        assert!(serde_json::from_value::<Claims>(present).is_ok());
    }

    #[test]
    fn data_scope_defaults_to_deny_and_executive_is_unrestricted() {
        let mut scoped = actor(&["crm:viewer"]);
        assert!(!scoped.has_data_scope(Some("KR01"), Some("AUTO")));
        scoped.sales_org_codes.push("KR01".into());
        assert!(scoped.has_data_scope(Some("KR01"), None));
        assert!(!scoped.has_data_scope(Some("VN01"), Some("ELEC")));
        assert!(actor(&["platform:executive"]).has_data_scope(None, None));
        assert!(actor(&["crm:admin"]).has_data_scope(None, None));
    }
}
