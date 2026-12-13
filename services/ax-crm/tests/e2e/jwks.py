# E2E·로컬 포털용 임시 OIDC 서버와 테스트 토큰 발급기 (로컬 전용, 실제 Keycloak 대체)
# - /certs: 토큰 서명 공개키 (e2e)
# - /auth·/token·/userinfo: 포털 로그인 흐름. 사용자를 고르면 해당 역할 토큰을 발급한다.
#   ponytail: PKCE·client 검증을 생략한 로컬 테스트 전용 흐름이다. 운영 인증에는 Keycloak을 쓴다.
import base64, html, json, secrets, sys, time, urllib.parse
from http.server import BaseHTTPRequestHandler, HTTPServer
from cryptography.hazmat.primitives.asymmetric import rsa, padding
from cryptography.hazmat.primitives import hashes
key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
pub = key.public_key().public_numbers()
b64 = lambda b: base64.urlsafe_b64encode(b).rstrip(b"=").decode()
n2b = lambda n: n.to_bytes((n.bit_length() + 7) // 8, "big")
ISS = "http://127.0.0.1:18081/realms/test"
JWKS = {"keys": [{"kty": "RSA", "kid": "e2e", "use": "sig", "alg": "RS256", "n": b64(n2b(pub.n)), "e": b64(n2b(pub.e))}]}
def token(sub, company, roles, orgs=()):
    h = b64(json.dumps({"alg": "RS256", "kid": "e2e", "typ": "JWT"}).encode())
    p = b64(json.dumps({"iss": ISS, "sub": sub, "company_code": company, "roles": roles, "sales_org_codes": list(orgs), "exp": int(time.time()) + 3600}).encode())
    sig = key.sign(f"{h}.{p}".encode(), padding.PKCS1v15(), hashes.SHA256())
    return f"{h}.{p}.{b64(sig)}"
USERS = {}
out = sys.argv[1]
for entry in [("rep", "C100", ["crm:sales-representative"]), ("mgr", "C100", ["crm:sales-manager"]),
    ("agent", "C100", ["crm:service-agent"]), ("smgr", "C100", ["crm:service-manager"]), ("admin", "C100", ["crm:admin"]),
    ("viewer", "C100", ["crm:viewer"]), ("other", "C200", ["crm:sales-manager"]), ("none", "C100", ["mes:operator"]),
    ("p1", "C100", ["crm:partner-sales"], ["KR01"]), ("p2", "C100", ["crm:partner-sales"], ["KR01"]),
    ("pmgr", "C100", ["crm:sales-manager"], ["KR01"]), ("pmgr2", "C100", ["crm:sales-manager"], ["KR02"])]:
    name, company, roles, *orgs = entry
    USERS[name] = (company, roles, orgs[0] if orgs else ["KR01"])
    open(f"{out}/{name}.tok", "w").write(token(name, *USERS[name]))
LOCAL = ("http://localhost:", "http://127.0.0.1:")
class H(BaseHTTPRequestHandler):
    def send(self, status, body=b"", ctype="application/json", headers=()):
        self.send_response(status)
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "Authorization, Content-Type")
        if body: self.send_header("Content-Type", ctype)
        for k, v in headers: self.send_header(k, v)
        self.end_headers(); self.wfile.write(body)
    def do_OPTIONS(self): self.send(204)
    def do_GET(self):
        url = urllib.parse.urlsplit(self.path); q = dict(urllib.parse.parse_qsl(url.query))
        if url.path.endswith("/certs"): return self.send(200, json.dumps(JWKS).encode())
        if url.path.endswith("/auth"):
            back = q.get("redirect_uri", "")
            if not back.startswith(LOCAL): return self.send(400, b"redirect_uri must be a local address", "text/plain")
            go = lambda **p: back + ("&" if "?" in back else "?") + urllib.parse.urlencode({**p, "state": q.get("state", "")})
            if q.get("prompt") == "none": return self.send(302, headers=[("Location", go(error="login_required"))])
            links = "".join(f'<li><a href="{html.escape(go(code=f"{n}.{secrets.token_hex(8)}"))}">{n}</a> {html.escape(" ".join(r))} {html.escape(",".join(o))}</li>' for n, (c, r, o) in USERS.items())
            return self.send(200, f"<!doctype html><meta charset=utf-8><title>local OIDC</title><h1>로컬 테스트 로그인</h1><ul>{links}</ul>".encode(), "text/html; charset=utf-8")
        if url.path.endswith("/userinfo"):
            try: sub = json.loads(base64.urlsafe_b64decode(self.headers.get("Authorization", "").split(".")[1] + "==="))["sub"]
            except Exception: return self.send(401)
            return self.send(200, json.dumps({"sub": sub, "preferred_username": sub, "name": f"테스트 {sub}", "email": f"{sub}@local.test"}).encode())
        self.send(404)
    def do_POST(self):
        form = dict(urllib.parse.parse_qsl(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()))
        if not self.path.endswith("/token"): return self.send(404)
        user = (form.get("code") or form.get("refresh_token") or "").split(".")[0]
        if user not in USERS: return self.send(400, json.dumps({"error": "invalid_grant"}).encode())
        t = token(user, *USERS[user])
        self.send(200, json.dumps({"access_token": t, "id_token": t, "refresh_token": user, "token_type": "Bearer", "expires_in": 3600}).encode())
    def log_message(self, *a): pass
print("ready", flush=True)
HTTPServer(("127.0.0.1", 18081), H).serve_forever()
