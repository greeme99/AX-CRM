// AX-CRM 포털의 Keycloak Authorization Code + PKCE 로그인과 Bearer API 호출을 담당한다 (STD-AUTH-01, STD-AUTH-04).
// 토큰은 메모리에만 두고 저장소에 남기지 않는다. 새로고침 시 prompt=none으로 기존 SSO 세션을 조용히 재확인한다.
const issuer = window.AX_OIDC_ISSUER ?? 'http://localhost:8081/realms/ax-enterprise';
const clientId = 'ax-crm-web';
const pendingKey = 'ax.crm.oidc.pending';
const silentKey = 'ax.crm.oidc.silent-attempted';
const CALLBACK = ['code', 'state', 'session_state', 'iss', 'error', 'error_description'];
let tokens = null; // { access, refresh, id, expiresAt }

const b64url = (bytes) => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
const random = () => b64url(crypto.getRandomValues(new Uint8Array(32)));
const challenge = async (v) => b64url(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(v))));

function callbackUrl() {
  const url = new URL(location.href);
  CALLBACK.forEach((k) => url.searchParams.delete(k));
  url.hash = '';
  return url.toString();
}

export async function login({ silent = false } = {}) {
  const verifier = random();
  const state = random();
  sessionStorage.setItem(pendingKey, JSON.stringify({ verifier, state }));
  const url = new URL(`${issuer}/protocol/openid-connect/auth`);
  const params = {
    client_id: clientId, redirect_uri: callbackUrl(), response_type: 'code',
    scope: 'openid email profile ax-claims', code_challenge: await challenge(verifier), code_challenge_method: 'S256', state,
  };
  if (silent) params.prompt = 'none';
  url.search = new URLSearchParams(params).toString();
  location.assign(url);
}

async function tokenRequest(body) {
  const res = await fetch(`${issuer}/protocol/openid-connect/token`, { method: 'POST', body: new URLSearchParams({ client_id: clientId, ...body }) });
  if (!res.ok) throw new Error('SSO 토큰을 발급하지 못했습니다');
  const t = await res.json();
  if (!t.access_token) throw new Error('SSO access token이 없습니다');
  tokens = { access: t.access_token, refresh: t.refresh_token, id: t.id_token ?? tokens?.id, expiresAt: Date.now() + Math.max(0, (t.expires_in ?? 60) - 20) * 1000 };
}

/** 토큰 본문을 표시용으로만 읽는다. 검증은 서버가 수행한다. */
export function claims() {
  if (!tokens) return {};
  const part = tokens.access.split('.')[1].replaceAll('-', '+').replaceAll('_', '/');
  return JSON.parse(decodeURIComponent(escape(atob(part))));
}

async function profile() {
  const res = await fetch(`${issuer}/protocol/openid-connect/userinfo`, { headers: { Authorization: `Bearer ${tokens.access}` } });
  const p = res.ok ? await res.json() : {};
  const c = claims();
  return { name: p.name || p.preferred_username || p.email || '사용자', email: p.email || '', empNo: p.emp_no || '', dept: p.dept || '', title: p.title || '', roles: c.roles || [] };
}

function clean() {
  const url = new URL(location.href);
  CALLBACK.forEach((k) => url.searchParams.delete(k));
  history.replaceState(history.state, document.title, `${url.pathname}${url.search}${url.hash}`);
}

/** 콜백을 처리하거나 silent 확인을 시도한다. 로그인되면 사용자 정보를, 아니면 null을 돌려준다. */
export async function start() {
  const params = new URLSearchParams(location.search);
  const error = params.get('error');
  if (error) {
    clean();
    if (error === 'login_required' || error === 'interaction_required') return null;
    throw new Error(`SSO 로그인에 실패했습니다 (${error})`);
  }
  const code = params.get('code');
  if (code) {
    const pending = JSON.parse(sessionStorage.getItem(pendingKey) || 'null');
    sessionStorage.removeItem(pendingKey);
    if (!pending || params.get('state') !== pending.state) { clean(); throw new Error('SSO 로그인 상태를 확인할 수 없습니다'); }
    await tokenRequest({ grant_type: 'authorization_code', redirect_uri: callbackUrl(), code, code_verifier: pending.verifier });
    clean();
    sessionStorage.removeItem(silentKey);
    const user = await profile();
    window.AX_USER = user;
    window.AX_LOGOUT = async () => {
      const idToken = tokens?.id;
      tokens = null; sessionStorage.removeItem(pendingKey); sessionStorage.removeItem(silentKey);
      return idToken ? { idToken, clientId } : null; // ax-common.js가 id_token_hint로 쓴다
    };
    return user;
  }
  if (!sessionStorage.getItem(silentKey)) {
    sessionStorage.setItem(silentKey, '1'); // 탭 단위 1회 가드로 리다이렉트 루프를 막는다
    await login({ silent: true });
  }
  return null;
}

async function bearer() {
  if (!tokens) throw new Error('로그인이 필요합니다');
  if (Date.now() >= tokens.expiresAt && tokens.refresh) {
    try { await tokenRequest({ grant_type: 'refresh_token', refresh_token: tokens.refresh }); } catch { tokens = null; throw new Error('세션이 만료되었습니다. 다시 로그인하세요'); }
  }
  return tokens.access;
}

/** CRM API 호출. 쓰기 요청에는 Idempotency-Key를, 버전이 있으면 If-Match-Version을 붙인다. */
export async function api(path, { method = 'GET', body, version } = {}) {
  const headers = { Authorization: `Bearer ${await bearer()}`, 'X-Trace-Id': crypto.randomUUID() };
  if (method !== 'GET') headers['Idempotency-Key'] = crypto.randomUUID();
  if (version) headers['If-Match-Version'] = String(version);
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const res = await fetch(`/api/v1${path}`, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  const data = res.status === 204 ? null : await res.json().catch(() => null);
  if (!res.ok) throw new Error(data?.detail ? `${data.title} (${data.detail})` : data?.title || `HTTP ${res.status}`);
  return data;
}
