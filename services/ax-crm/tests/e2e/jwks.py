# E2E용 임시 JWKS 서버와 테스트 토큰 발급기 (로컬 전용, 실제 Keycloak 대체)
import base64, json, sys, time, threading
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
out = sys.argv[1]
for entry in [("rep", "C100", ["crm:sales-representative"]), ("mgr", "C100", ["crm:sales-manager"]),
    ("agent", "C100", ["crm:service-agent"]), ("smgr", "C100", ["crm:service-manager"]), ("admin", "C100", ["crm:admin"]),
    ("viewer", "C100", ["crm:viewer"]), ("other", "C200", ["crm:sales-manager"]), ("none", "C100", ["mes:operator"]),
    ("p1", "C100", ["crm:partner-sales"], ["KR01"]), ("p2", "C100", ["crm:partner-sales"], ["KR01"]),
    ("pmgr", "C100", ["crm:sales-manager"], ["KR01"])]:
    name, company, roles, *orgs = entry
    open(f"{out}/{name}.tok", "w").write(token(name, company, roles, orgs[0] if orgs else ["KR01"]))
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps(JWKS).encode()
        self.send_response(200 if self.path.endswith("/certs") else 404); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
print("ready", flush=True)
HTTPServer(("127.0.0.1", 18081), H).serve_forever()
