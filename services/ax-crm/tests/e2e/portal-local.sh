#!/usr/bin/env bash
# 로컬 포털 확인용 (로컬 전용): 일회성 Postgres + 임시 OIDC(jwks.py) + CRM 서비스를 띄우고 e2e 시나리오로 데이터를 채운다.
# 포털 사본에만 임시 OIDC 주소를 주입하므로 저장소 포털 코드는 그대로다. 종료(Ctrl+C) 시 컨테이너·프로세스·사본을 정리한다.
set -u
cd "$(dirname "$0")/../.."
D=tests/e2e; C=axcrm-portal-pg; PG=${PG_PORT:-25471}; ISS=http://127.0.0.1:18081/realms/test
P=$(mktemp -d); LOG=$(mktemp)
cleanup() { kill ${SP:-} ${JP:-} 2>/dev/null; docker rm -f $C >/dev/null 2>&1; rm -rf "$P" "$LOG" $D/*.tok $D/body.json $D/utf8.json; }
trap cleanup EXIT INT TERM
PY=$(command -v python || command -v python3)
# run.sh는 `python`을 부르므로 python3만 있으면 함수로 연결한다(백그라운드 프로세스에는 $PY를 직접 써서 PID로 종료).
command -v python >/dev/null || { python() { python3 "$@"; }; export -f python; }
cp -r ../../portal/. "$P"/
echo "window.AX_OIDC_ISSUER = '$ISS';" > "$P/oidc-local.js"
sed -i 's#<script type="module" src="./crm-app.js"></script>#<script src="./oidc-local.js"></script>\n    &#' "$P/crm.html"
docker run -d --rm --name $C -e POSTGRES_PASSWORD=e2elocal -e POSTGRES_DB=crm -p 127.0.0.1:$PG:5432 postgres:16-alpine >/dev/null || exit 1
until docker exec $C pg_isready -U postgres -d crm >/dev/null 2>&1; do sleep 1; done
cargo build -q || exit 1
"$PY" $D/jwks.py $D >/dev/null 2>&1 & JP=$!
until curl -sf -o /dev/null $ISS/protocol/openid-connect/certs; do sleep 1; done
DATABASE_URL=postgres://postgres:e2elocal@127.0.0.1:$PG/crm OIDC_ISSUER=$ISS PORT=14060 WEB_PORT=13003 OUTBOX_TRANSPORT=shadow PORTAL_DIR="$P" \
  ./target/debug/ax-crm > "$LOG" 2>&1 & SP=$!
until curl -sf -o /dev/null http://127.0.0.1:14060/api/v1/health/ready; do kill -0 $SP 2>/dev/null || { cat "$LOG"; exit 1; }; sleep 1; done
if [ "${SEED:-1}" = 1 ]; then
  bash $D/run.sh | tail -1
  # Account 360 확인용 거래처 Projection (MDM 거래처 이벤트)
  curl -s -o /dev/null -w 'seed account %{http_code}\n' -X POST http://127.0.0.1:14060/api/v1/internal/events \
    -H "Authorization: Bearer $(cat $D/admin.tok)" -H "Idempotency-Key: $("$PY" -c 'import uuid;print(uuid.uuid4())')" -H 'Content-Type: application/json' \
    -d "{\"specversion\":\"1.0\",\"id\":\"$("$PY" -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/domains/mdm\",\"type\":\"com.ax.mdm.partner.created.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"id\":\"0193a000-0000-7000-8000-000000000001\",\"partnerCode\":\"ACME\",\"partnerName\":\"Acme Battery\",\"status\":\"ACTIVE\",\"countryCode\":\"KR\",\"roles\":[{\"role\":\"CUSTOMER\",\"currency\":\"KRW\",\"isActive\":true}]}}"
fi
echo "포털: http://localhost:13003/crm.html  (로그인 화면에서 사용자 선택, Ctrl+C로 종료)"
wait $SP
