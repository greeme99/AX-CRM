#!/usr/bin/env bash
# AX-CRM Rust 서비스 E2E 시나리오 (임시 JWKS + 일회성 Postgres)
D="$(dirname "$0")"; B=http://127.0.0.1:14060/api/v1; PASS=0; FAIL=0
tok() { cat "$D/$1.tok"; }
call() { # who method path [version] [body]
  local args=(-s -o "$D/body.json" -w "%{http_code}" -X "$2" "$B$3" -H "Authorization: Bearer $(tok $1)" -H "Idempotency-Key: $(python -c 'import uuid;print(uuid.uuid4())')")
  [ -n "$4" ] && args+=(-H "If-Match-Version: $4"); [ -n "$5" ] && args+=(-H "Content-Type: application/json" -d "$5")
  curl "${args[@]}"
}
check() { if [ "$2" = "$3" ]; then PASS=$((PASS+1)); echo "PASS $1 ($2)"; else FAIL=$((FAIL+1)); echo "FAIL $1 expected $3 got $2 :: $(head -c 300 "$D/body.json")"; fi; }
j() { python -c "import json,sys;d=json.load(open(sys.argv[1],encoding='utf-8'));print(eval(sys.argv[2]))" "$D/body.json" "$1"; }
CUST=0193a000-0000-7000-8000-000000000001

check health "$(curl -s -o /dev/null -w '%{http_code}' $B/health)" 200
check ready "$(curl -s -o /dev/null -w '%{http_code}' $B/health/ready)" 200
check "no token 401" "$(curl -s -o "$D/body.json" -w '%{http_code}' $B/leads)" 401
check "problem+json type" "$(curl -s -D - -o /dev/null $B/leads | grep -i '^content-type' | tr -d '\r' | awk '{print $2}')" application/problem+json
check "non-crm role read 403" "$(call none GET /leads)" 403
check "lead create 201" "$(call rep POST /leads '' '{"prospectName":"Acme","contactName":"Kim","email":"kim@acme.test","source":"web"}')" 201
LEAD=$(j "d['id']"); V=$(j "d['version']")
check "lead camelCase" "$(j "'prospectName' in d")" True
check "viewer write 403" "$(call viewer POST /leads '' '{"prospectName":"X"}')" 403
check "missing idempotency key 400" "$(curl -s -o "$D/body.json" -w '%{http_code}' -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H 'Content-Type: application/json' -d '{"prospectName":"Y"}')" 400
check "other company 404" "$(call other GET /leads/$LEAD)" 404
check "qualify START" "$(call rep POST /leads/$LEAD/qualify "$V" '{"decision":"START"}')" 200; V=$(j "d['version']")
check "stale version 409" "$(call rep POST /leads/$LEAD/qualify 1 '{"decision":"QUALIFY"}')" 409
check "qualify QUALIFY" "$(call rep POST /leads/$LEAD/qualify "$V" '{"decision":"QUALIFY"}')" 200; V=$(j "d['version']")
check "convert" "$(call rep POST /leads/$LEAD/convert "$V" "{\"erpCustomerId\":\"$CUST\",\"opportunityName\":\"Acme Battery\",\"expectedAmount\":\"1500000.50\",\"currency\":\"krw\"}")" 200
OPP=$(j "d['opportunity']['id']"); OV=$(j "d['opportunity']['version']")
check "amount as string" "$(j "d['opportunity']['expectedAmount']")" 1500000.5000
check "list leads page" "$(call rep GET '/leads?size=10')" 200
check "page shape" "$(j "sorted(d.keys())")" "['items', 'page', 'size', 'total']"
check "rep stage change 403" "$(call rep POST /opportunities/$OPP/stage "$OV" '{"stage":"PROPOSAL"}')" 403
for s in DISCOVERY PROPOSAL NEGOTIATION WON; do check "stage $s" "$(call mgr POST /opportunities/$OPP/stage "$OV" "{\"stage\":\"$s\"}")" 200; OV=$(j "d['version']"); done
check "quotation handoff rejected 400 (D2)" "$(call mgr POST /opportunities/$OPP/handoff "$OV" '{"handoffType":"QUOTATION"}')" 400
check "handoff 202" "$(call mgr POST /opportunities/$OPP/handoff "$OV" '{"handoffType":"SALES_ORDER"}')" 202
check "contact create" "$(call agent POST /contacts '' "{\"erpCustomerId\":\"$CUST\",\"fullName\":\"Lee\",\"email\":\"lee@acme.test\"}")" 201
CON=$(j "d['id']")
check "interaction" "$(call agent POST /interactions '' "{\"contactId\":\"$CON\",\"erpCustomerId\":\"$CUST\",\"channel\":\"PHONE\",\"subject\":\"Inquiry\",\"content\":\"Late delivery\",\"occurredAt\":\"2026-12-10T09:00:00Z\"}")" 201
check "timeline" "$(call viewer GET /accounts/$CUST/timeline)" 200
check "timeline has entry" "$(j "len(d)>0")" True
check "sr create" "$(call agent POST /service-requests '' "{\"erpCustomerId\":\"$CUST\",\"title\":\"Defect\",\"description\":\"Cell defect\",\"priority\":\"HIGH\"}")" 201
SR=$(j "d['id']"); SV=$(j "d['version']")
check "sr assign" "$(call agent POST /service-requests/$SR/assign "$SV" '{"queue":"Q1","assigneeId":"agent"}')" 200; SV=$(j "d['version']")
check "sr progress" "$(call agent POST /service-requests/$SR/status "$SV" '{"status":"IN_PROGRESS"}')" 200; SV=$(j "d['version']")
check "sr resolve" "$(call agent POST /service-requests/$SR/resolve "$SV" '{"resolutionCode":"FIX","resolutionNote":"Replaced"}')" 200; SV=$(j "d['version']")
check "agent close 403" "$(call agent POST /service-requests/$SR/close $SV)" 403
check "sr close" "$(call smgr POST /service-requests/$SR/close $SV)" 200
check "claim create" "$(call agent POST /customer-claims '' "{\"erpCustomerId\":\"$CUST\",\"title\":\"Claim\",\"description\":\"Leak\",\"severity\":\"CRITICAL\"}")" 201
CL=$(j "d['id']"); CV=$(j "d['version']")
check "close before qms 409" "$(call smgr POST /customer-claims/$CL/close "$CV" '{"customerResponse":"x"}')" 409
check "refer 202" "$(call smgr POST /customer-claims/$CL/refer-to-qms $CV)" 202
QC=$(j "d['qmsCorrelationId']")
EV=$(python -c 'import uuid;print(uuid.uuid4())')
QE="{\"specversion\":\"1.0\",\"id\":\"$EV\",\"source\":\"/domains/qms\",\"type\":\"com.ax.qms.customer-claim.status-changed.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"qmsCorrelationId\":\"$QC\",\"qmsCaseId\":\"0193a000-0000-7000-8000-0000000000c1\"}}"
check "event non-admin 403" "$(call mgr POST /internal/events '' "$QE")" 403
check "event consume" "$(call admin POST /internal/events '' "$QE")" 200
check "event duplicate" "$(call admin POST /internal/events '' "$QE")" 200
check "duplicate flag" "$(j "d['duplicate']")" True
check "claim response ready" "$(call smgr GET /customer-claims/$CL)" 200; CV=$(j "d['version']")
check "claim status" "$(j "d['status']")" RESPONSE_READY
check "claim close" "$(call smgr POST /customer-claims/$CL/close "$CV" '{"customerResponse":"Replaced done"}')" 200
XE="{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/domains/erp\",\"type\":\"com.ax.erp.customer.updated.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C200\",\"erpCustomerId\":\"$CUST\"}}"
check "cross-company event 403" "$(call admin POST /internal/events '' "$XE")" 403
HC=$(python -c 'import uuid;print(uuid.uuid4())')
check "claim re-ready blocked 409" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$HC\",\"source\":\"/domains/qms\",\"type\":\"com.ax.qms.customer-claim.status-changed.v1\",\"time\":\"2026-12-10T11:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"qmsCorrelationId\":\"$QC\"}}")" 409
check "security headers" "$(curl -s -D - -o /dev/null http://127.0.0.1:13003/crm.html | grep -ci '^x-frame-options: SAMEORIGIN')" 1
check "csp header" "$(curl -s -D - -o /dev/null http://127.0.0.1:13003/crm.html | grep -ci "^content-security-policy: default-src 'self'")" 1
check "insights" "$(call viewer GET /insights)" 200
IN=$(j "d[0]['id'] if d else ''"); IV=$(j "d[0]['version'] if d else ''")
[ -n "$IN" ] && check "insight reject by rep 403 (NestJS parity)" "$(call rep POST /insights/$IN/reject "$IV" '{"reason":"Weak evidence"}')" 403
check "unsupported event 422" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/x\",\"type\":\"com.ax.x.y.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\"}}")" 422
check "outbox relay" "$(call admin POST /internal/outbox/relay)" 200
check "relay delivered >0" "$(j "d['delivered']>0")" True
# 멱등 재전송: 같은 키·같은 본문은 같은 응답 재생
K=$(python -c 'import uuid;print(uuid.uuid4())')
A=$(curl -s -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Replay"}')
Bv=$(curl -s -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Replay"}')
check "idempotent replay same body" "$([ "$A" = "$Bv" ] && echo same || echo diff)" same
check "idempotency conflict 409" "$(curl -s -o "$D/body.json" -w '%{http_code}' -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Other"}')" 409
check "portal served" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/crm.html)" 200
check "root redirect" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/)" 307
check "api on web port" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/api/v1/health)" 200
printf '{"prospectName":"한글 고객","source":"전시회"}' > "$D/utf8.json"
check "utf8 body" "$(curl -s -o "$D/body.json" -w '%{http_code}' -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $(python -c 'import uuid;print(uuid.uuid4())')" -H 'Content-Type: application/json; charset=utf-8' --data-binary @"$D/utf8.json")" 201
check "utf8 roundtrip" "$(python -c "import json;print(json.load(open('$D/body.json',encoding='utf-8'))['prospectName']=='한글 고객')")" True
echo "RESULT pass=$PASS fail=$FAIL"
