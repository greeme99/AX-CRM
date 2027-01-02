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
# 계층 등록은 ERP 거래처 Projection 존재를 전제하므로(a3c77d3) ERP 이벤트로 Projection부터 만든다.
check "seed erp customer" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/domains/erp\",\"type\":\"com.ax.erp.customer.updated.v1\",\"time\":\"2026-12-10T08:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"erpCustomerId\":\"$CUST\",\"customerCode\":\"ACME\",\"customerName\":\"Acme\",\"status\":\"ACTIVE\",\"countryCode\":\"KR\",\"currency\":\"KRW\"}}")" 200
# 데이터 범위 시드: 테스트 거래처를 KR01 영업조직 계층에 등록 (토큰 기본 범위 KR01)
check "seed hierarchy" "$(call admin POST /accounts/hierarchy '' "{\"erpCustomerId\":\"$CUST\",\"level\":\"HQ\",\"salesOrgCode\":\"KR01\"}")" 201

check health "$(curl -s -o /dev/null -w '%{http_code}' $B/health)" 200
check ready "$(curl -s -o /dev/null -w '%{http_code}' $B/health/ready)" 200
check "no token 401" "$(curl -s -o "$D/body.json" -w '%{http_code}' $B/leads)" 401
check "problem+json type" "$(curl -s -D - -o /dev/null $B/leads | grep -i '^content-type' | tr -d '\r' | awk '{print $2}')" application/problem+json
check "non-crm role read 403" "$(call none GET /leads)" 403
check "lead create 201" "$(call rep POST /leads '' '{"prospectName":"Acme","salesOrgCode":"KR01","contactName":"Kim","email":"kim@acme.test","source":"web"}')" 201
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
check "contact create" "$(call agent POST /contacts '' "{\"erpCustomerId\":\"$CUST\",\"fullName\":\"Lee\",\"salesOrgCode\":\"KR01\",\"email\":\"lee@acme.test\"}")" 201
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
IN=$(j "d['items'][0]['id'] if d['items'] else ''"); IV=$(j "d['items'][0]['version'] if d['items'] else ''")
[ -n "$IN" ] && check "insight reject by rep 403 (NestJS parity)" "$(call rep POST /insights/$IN/reject "$IV" '{"reason":"Weak evidence"}')" 403
check "unsupported event 422" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/x\",\"type\":\"com.ax.x.y.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\"}}")" 422
check "outbox relay" "$(call admin POST /internal/outbox/relay)" 200
check "relay delivered >0" "$(j "d['delivered']>0")" True
# 멱등 재전송: 같은 키·같은 본문은 같은 응답 재생
K=$(python -c 'import uuid;print(uuid.uuid4())')
A=$(curl -s -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Replay","salesOrgCode":"KR01"}')
Bv=$(curl -s -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Replay","salesOrgCode":"KR01"}')
check "idempotent replay same body" "$([ "$A" = "$Bv" ] && echo same || echo diff)" same
check "idempotency conflict 409" "$(curl -s -o "$D/body.json" -w '%{http_code}' -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $K" -H 'Content-Type: application/json' -d '{"prospectName":"Other","salesOrgCode":"KR01"}')" 409
check "portal served" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/crm.html)" 200
check "root redirect" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/)" 307
check "api on web port" "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:13003/api/v1/health)" 200
printf '{"prospectName":"한글 고객","salesOrgCode":"KR01","source":"전시회"}' > "$D/utf8.json"
check "utf8 body" "$(curl -s -o "$D/body.json" -w '%{http_code}' -X POST $B/leads -H "Authorization: Bearer $(tok rep)" -H "Idempotency-Key: $(python -c 'import uuid;print(uuid.uuid4())')" -H 'Content-Type: application/json; charset=utf-8' --data-binary @"$D/utf8.json")" 201
check "utf8 roundtrip" "$(python -c "import json;print(json.load(open('$D/body.json',encoding='utf-8'))['prospectName']=='한글 고객')")" True
# PRM 선점 보호: 다른 등록자의 보호 중 건과 겹치면 승인 차단, 만료된 보호는 차단하지 않음
FUT=$(date -u -d '+30 day' +%F); PAST=$(date -u -d '-1 day' +%F)
check "deal p1 create" "$(call p1 POST /partner/deal-registrations '' '{"prospectName":"Proto Co","salesOrgCode":"KR01"}')" 201; D1=$(j "d['id']"); D1V=$(j "d['version']")
check "deal p1 approve" "$(call pmgr POST /partner/deal-registrations/$D1/review $D1V "{\"decision\":\"APPROVE\",\"protectionUntil\":\"$FUT\"}")" 200
check "deal p2 create overlap" "$(call p2 POST /partner/deal-registrations '' '{"prospectName":"proto co","salesOrgCode":"KR01"}')" 201; D2=$(j "d['id']"); D2V=$(j "d['version']")
check "deal partner conflict count hidden" "$(j "d.get('protectedConflictCount')")" None
check "deal manager list conflict" "$(call pmgr GET /partner/deal-registrations)" 200
check "deal manager sees conflict count" "$(j "[i['protectedConflictCount'] for i in d['items'] if i['id']=='$D2'][0]")" 1
check "deal partner dup count hidden" "$(j "d.get('duplicateCandidateCount')")" None
check "deal manager list" "$(call pmgr GET /partner/deal-registrations)" 200
check "deal manager sees dup count" "$(j "any(i.get('duplicateCandidateCount') for i in d['items'])")" True
check "deal p2 approve blocked 409" "$(call pmgr POST /partner/deal-registrations/$D2/review $D2V "{\"decision\":\"APPROVE\",\"protectionUntil\":\"$FUT\"}")" 409
check "deal p2 mark conflict" "$(call pmgr POST /partner/deal-registrations/$D2/review $D2V '{"decision":"CONFLICT","reason":"protected by another partner"}')" 200
check "deal p1 unapproved create" "$(call p1 POST /partner/deal-registrations '' '{"prospectName":"Old Co","salesOrgCode":"KR01"}')" 201; D3=$(j "d['id']"); D3V=$(j "d['version']")
check "deal approve past protection 400" "$(call pmgr POST /partner/deal-registrations/$D3/review $D3V "{\"decision\":\"APPROVE\",\"protectionUntil\":\"$PAST\"}")" 400
check "deal p2 unprotected create" "$(call p2 POST /partner/deal-registrations '' '{"prospectName":"Old Co","salesOrgCode":"KR01"}')" 201; D4=$(j "d['id']"); D4V=$(j "d['version']")
check "deal manager list unprotected" "$(call pmgr GET /partner/deal-registrations)" 200
check "deal p2 unprotected count 0" "$(j "[i['protectedConflictCount'] for i in d['items'] if i['id']=='$D4'][0]")" 0
check "deal p2 unprotected approve" "$(call pmgr POST /partner/deal-registrations/$D4/review $D4V "{\"decision\":\"APPROVE\",\"protectionUntil\":\"$FUT\"}")" 200
# PRM 동시 승인: 겹치는 두 등록을 병렬로 APPROVE하면 회사 단위 잠금으로 1건만 승인(200), 나머지는 409
approve_bg() { curl -s -o /dev/null -w "%{http_code}" -X POST "$B/partner/deal-registrations/$1/review" -H "Authorization: Bearer $(tok pmgr)" \
  -H "Idempotency-Key: $(python -c 'import uuid;print(uuid.uuid4())')" -H "If-Match-Version: $2" -H "Content-Type: application/json" \
  -d "{\"decision\":\"APPROVE\",\"protectionUntil\":\"$FUT\"}" > "$D/race-$3"; }
for R in 1 2 3 4 5; do
  call p1 POST /partner/deal-registrations '' "{\"prospectName\":\"Race $R\",\"salesOrgCode\":\"KR01\"}" >/dev/null; RA=$(j "d['id']"); RAV=$(j "d['version']")
  call p2 POST /partner/deal-registrations '' "{\"prospectName\":\"race $R\",\"salesOrgCode\":\"KR01\"}" >/dev/null; RB=$(j "d['id']"); RBV=$(j "d['version']")
  approve_bg "$RA" "$RAV" a & approve_bg "$RB" "$RBV" b & wait
  check "deal concurrent approve round $R" "$(printf '%s\n' "$(cat "$D/race-a")" "$(cat "$D/race-b")" | sort | tr '\n' ' ')" "200 409 "
done
# Deal 목록의 Opportunity 단계: 전환 전 null, 전환 후 Opportunity 단계를 따라감
check "deal stage before convert" "$(call p1 GET /partner/deal-registrations)" 200; D1V=$(j "[i['version'] for i in d['items'] if i['id']=='$D1'][0]")
check "deal stage null before convert" "$(j "[i['opportunityStage'] for i in d['items'] if i['id']=='$D1'][0]")" None
check "deal convert p1" "$(call p1 POST /partner/deal-registrations/$D1/convert $D1V)" 200; DO=$(j "d['opportunity']['id']"); DOV=$(j "d['opportunity']['version']")
check "deal stage after convert" "$(call p1 GET /partner/deal-registrations)" 200
check "deal stage open" "$(j "[i['opportunityStage'] for i in d['items'] if i['id']=='$D1'][0]")" OPEN
check "deal opp stage change" "$(call pmgr POST /opportunities/$DO/stage $DOV '{"stage":"DISCOVERY"}')" 200
check "deal stage follows" "$(call p1 GET /partner/deal-registrations)" 200
check "deal stage discovery" "$(j "[i['opportunityStage'] for i in d['items'] if i['id']=='$D1'][0]")" DISCOVERY
# PRM Lead 수락 기한: 기한이 지난 미수락 배정은 재배정을 막지 않음
check "dist lead create" "$(call pmgr POST /leads '' '{"prospectName":"Dist Co","salesOrgCode":"KR01"}')" 201; DL=$(j "d['id']"); DLV=$(j "d['version']")
check "dist lead assign p1" "$(call pmgr POST /partner/leads/$DL/assign $DLV "{\"assigneeId\":\"p1\",\"acceptBy\":\"$(date -u -d '+2 sec' +%FT%TZ)\"}")" 201; DLV=$(j "d['lead']['version']")
check "nested camel assignment" "$(j "d['assignment'].get('assignedTo')+' '+d['lead'].get('ownerId')")" "p1 p1"
sleep 3
check "dist lead reassign after expiry" "$(call pmgr POST /partner/leads/$DL/assign $DLV "{\"assigneeId\":\"p2\",\"acceptBy\":\"$(date -u -d '+1 day' +%FT%TZ)\"}")" 201; DLA=$(j "d['assignment']['id']")
check "my assignments p1" "$(call p1 GET /partner/lead-assignments)" 200
check "my assignments p1 expired" "$(j "[i['status'] for i in d['items'] if i['leadId']=='$DL'][0]")" EXPIRED
check "my assignments p2" "$(call p2 GET /partner/lead-assignments)" 200
check "my assignments p2 assigned" "$(j "[i['status']+' '+i['prospectName'] for i in d['items'] if i['id']=='$DLA'][0]")" "ASSIGNED Dist Co"
check "dist lead accept p2" "$(call p2 POST /partner/leads/$DL/assignments/$DLA/accept)" 200
check "my assignments p2 accepted" "$(call p2 GET /partner/lead-assignments)" 200
check "my assignments p2 accepted status" "$(j "[i['status'] for i in d['items'] if i['id']=='$DLA'][0]")" ACCEPTED
# PRM Lead 배정 거절: 본인 미수락 건만, 사유 필수, Lead 담당자는 배정한 매니저로 복귀 후 재배정 가능
check "decline lead create" "$(call pmgr POST /leads '' '{"prospectName":"Decline Co","salesOrgCode":"KR01"}')" 201; XL=$(j "d['id']"); XLV=$(j "d['version']")
check "decline lead assign p1" "$(call pmgr POST /partner/leads/$XL/assign $XLV "{\"assigneeId\":\"p1\",\"acceptBy\":\"$(date -u -d '+1 day' +%FT%TZ)\"}")" 201; XA=$(j "d['assignment']['id']")
check "decline without reason 400" "$(call p1 POST /partner/leads/$XL/assignments/$XA/decline '' '{}')" 400
check "decline by other partner 409" "$(call p2 POST /partner/leads/$XL/assignments/$XA/decline '' '{"reason":"not mine"}')" 409
check "decline p1" "$(call p1 POST /partner/leads/$XL/assignments/$XA/decline '' '{"reason":"no capacity"}')" 200
check "decline status" "$(j "d['status']")" DECLINED
check "decline twice 409" "$(call p1 POST /partner/leads/$XL/assignments/$XA/decline '' '{"reason":"again"}')" 409
check "accept after decline 409" "$(call p1 POST /partner/leads/$XL/assignments/$XA/accept)" 409
check "decline owner restored" "$(call pmgr GET /leads/$XL)" 200; XLV=$(j "d['version']")
check "decline owner is manager" "$(j "d['ownerId']")" pmgr
check "my assignments p1 declined" "$(call p1 GET /partner/lead-assignments)" 200
check "my assignments p1 declined status" "$(j "[i['status'] for i in d['items'] if i['id']=='$XA'][0]")" DECLINED
check "decline reassign p2" "$(call pmgr POST /partner/leads/$XL/assign $XLV "{\"assigneeId\":\"p2\",\"acceptBy\":\"$(date -u -d '+1 day' +%FT%TZ)\"}")" 201
# 매니저 배정 현황: 매니저·관리자만, Lead 데이터 범위 안 배정 전체, 거절 사유 포함
check "managed assignments partner 403" "$(call p1 GET /partner/lead-assignments/managed)" 403
check "managed assignments pmgr" "$(call pmgr GET /partner/lead-assignments/managed)" 200
check "managed declined reason" "$(j "[i['status']+' '+i['assignedTo']+' '+i['declineReason'] for i in d['items'] if i['id']=='$XA'][0]")" "DECLINED p1 no capacity"
check "managed reassigned open" "$(j "[i['status']+' '+i['leadOwnerId'] for i in d['items'] if i['leadId']=='$XL' and i['assignedTo']=='p2'][0]")" "ASSIGNED p2"
check "managed accepted" "$(j "[i['status'] for i in d['items'] if i['id']=='$DLA'][0]")" ACCEPTED
check "managed other scope" "$(call pmgr2 GET /partner/lead-assignments/managed)" 200
check "managed other scope empty" "$(j "len([i for i in d['items'] if i['leadId']=='$XL'])")" 0
check "managed admin all" "$(call admin GET /partner/lead-assignments/managed)" 200
check "managed admin sees" "$(j "len([i for i in d['items'] if i['leadId']=='$XL'])")" 2
# 환율표·다통화 환산 (D4): 저장 시 직전 환율·환율일·KRW 환산액 고정, KRW는 1, 환율 없으면 422
YDAY=$(date -u -d '-1 day' +%F); TDAY=$(date -u +%F)
check "fx non-admin 403" "$(call rep PUT /exchange-rates/USD/$YDAY '' '{"rateToKrw":"1350.5"}')" 403
check "fx base currency 400" "$(call admin PUT /exchange-rates/KRW/$YDAY '' '{"rateToKrw":"1"}')" 400
check "fx non-positive 400" "$(call admin PUT /exchange-rates/USD/$YDAY '' '{"rateToKrw":"0"}')" 400
check "fx put USD yesterday" "$(call admin PUT /exchange-rates/USD/$YDAY '' '{"rateToKrw":"1350.5"}')" 200
check "fx list" "$(call rep GET '/exchange-rates?currency=USD')" 200
check "fx list rate" "$(j "d['items'][0]['rateToKrw']")" 1350.500000
check "opp usd create" "$(call rep POST /opportunities '' '{"name":"FX Deal","expectedAmount":"100","currency":"usd","salesOrgCode":"KR01"}')" 201; FO=$(j "d['id']"); FOV=$(j "d['version']")
check "opp usd fx rate" "$(j "d['fxRate']")" 1350.500000
check "opp usd fx date" "$(j "d['fxRateDate']")" "$YDAY"
check "opp usd krw" "$(j "d['expectedAmountKrw']")" 135050.0000
check "fx put USD today" "$(call admin PUT /exchange-rates/USD/$TDAY '' '{"rateToKrw":"1400"}')" 200
check "opp fixed after new rate" "$(call rep GET /opportunities/$FO)" 200
check "opp still old rate" "$(j "d['fxRate']")" 1350.500000
check "opp name edit" "$(call rep PATCH /opportunities/$FO $FOV '{"name":"FX Deal 2"}')" 200; FOV=$(j "d['version']")
check "opp name edit keeps rate" "$(j "d['fxRate']")" 1350.500000
check "opp amount edit" "$(call rep PATCH /opportunities/$FO $FOV '{"expectedAmount":"200"}')" 200
check "opp amount edit refixes krw" "$(j "d['expectedAmountKrw']")" 280000.0000
check "opp krw create" "$(call rep POST /opportunities '' '{"name":"KRW Deal","expectedAmount":"5000","currency":"KRW","salesOrgCode":"KR01"}')" 201
check "opp krw rate 1" "$(j "d['fxRate']+' '+d['expectedAmountKrw']")" "1.000000 5000.0000"
check "opp no rate 422" "$(call rep POST /opportunities '' '{"name":"EUR Deal","expectedAmount":"10","currency":"EUR","salesOrgCode":"KR01"}')" 422
FXI=0193a000-0000-7000-8000-0000000000f1
check "fx item event" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/domains/mdm\",\"type\":\"com.ax.mdm.item.created.v1\",\"time\":\"2026-12-10T10:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"id\":\"$FXI\",\"itemCode\":\"FX-ITEM\",\"status\":\"ACTIVE\"}}")" 200
check "quote usd create" "$(call rep POST /partner/opportunities/$FO/quotes '' "{\"currency\":\"USD\",\"lines\":[{\"itemId\":\"$FXI\",\"quantity\":\"2\",\"unitPrice\":\"10.5\"}]}")" 201
check "quote usd fixed" "$(j "d['fxRate']+' '+d['fxRateDate']+' '+d['totalAmountKrw']")" "1400.000000 $TDAY 29400.0000"
check "nested camel quote lines" "$(j "d['lines'][0].get('itemId')")" "$FXI"
check "quote list" "$(call rep GET /partner/opportunities/$FO/quotes)" 200
check "nested camel quote list" "$(j "d['items'][0].get('totalAmountKrw')")" 29400.0000
check "quote no rate 422" "$(call rep POST /partner/opportunities/$FO/quotes '' "{\"currency\":\"EUR\",\"lines\":[{\"itemId\":\"$FXI\",\"quantity\":\"1\",\"unitPrice\":\"1\"}]}")" 422
# 상태별 견적 목록: 범위 안 Opportunity, 매니저가 아니면 본인 소유 Opportunity 견적만
check "quote by status create" "$(call rep POST /partner/opportunities/$FO/quotes '' "{\"currency\":\"KRW\",\"lines\":[{\"itemId\":\"$FXI\",\"quantity\":\"1\",\"unitPrice\":\"100\"}]}")" 201; QB=$(j "d['id']"); QBV=$(j "d['version']")
check "quote by status submit" "$(call rep POST /partner/quotes/$QB/submit $QBV)" 200; QBV=$(j "d['version']")
check "quote by status bad status 400" "$(call pmgr GET '/partner/quotes?status=OPEN')" 400
check "quote by status manager" "$(call pmgr GET '/partner/quotes?status=SUBMITTED')" 200
check "quote by status manager sees" "$(j "[i['opportunityName'] for i in d['items'] if i['id']=='$QB'][0]")" "FX Deal 2"
check "quote by status owner" "$(call rep GET '/partner/quotes?status=SUBMITTED')" 200
check "quote by status owner sees" "$(j "len([i for i in d['items'] if i['id']=='$QB'])")" 1
check "quote by status other partner" "$(call p1 GET '/partner/quotes?status=SUBMITTED')" 200
check "quote by status other partner hidden" "$(j "len([i for i in d['items'] if i['id']=='$QB'])")" 0
check "quote by status out of scope" "$(call pmgr2 GET '/partner/quotes?status=SUBMITTED')" 200
check "quote by status out of scope hidden" "$(j "len([i for i in d['items'] if i['id']=='$QB'])")" 0
check "quote by status approve" "$(call pmgr POST /partner/quotes/$QB/review $QBV '{"decision":"APPROVE"}')" 200
check "quote by status approved" "$(call rep GET '/partner/quotes?status=APPROVED')" 200
check "quote by status approved listed" "$(j "[i['status'] for i in d['items'] if i['id']=='$QB'][0]")" APPROVED
check "quote by status all" "$(call rep GET /partner/quotes)" 200
check "quote by status all count" "$(j "len([i for i in d['items'] if i['opportunityId']=='$FO']) >= 2")" True
# PRM 지표: 매니저·관리자만, 데이터 범위 안 상태별 건수와 비율(분모 0이면 null)
check "metrics partner 403" "$(call p1 GET /partner/metrics)" 403
check "metrics pmgr" "$(call pmgr GET /partner/metrics)" 200
check "metrics deal rates" "$(j "all(0 <= d['dealRegistrations'][k] <= 100 for k in ('approvalRate','conversionRate'))")" True
check "metrics deal counts" "$(j "sum(i['count'] for i in d['dealRegistrations']['byStatus']) > 0")" True
check "metrics lead rate" "$(j "0 <= d['leadAssignments']['acceptanceRate'] <= 100")" True
check "metrics quote approved" "$(j "[i['count'] for i in d['quotes']['byStatus'] if i['status']=='APPROVED'][0] >= 1")" True
check "metrics quote rate" "$(j "d['quotes']['approvalRate']")" 100.0
check "metrics out of scope" "$(call pmgr2 GET /partner/metrics)" 200
check "metrics out of scope empty" "$(j "(d['dealRegistrations']['byStatus'], d['dealRegistrations']['approvalRate'])")" "([], None)"
check "metrics admin" "$(call admin GET /partner/metrics)" 200
# 멀티 파이프라인: 메타데이터 4종, 생성·필터·대시보드 byPipeline
check "pipelines list" "$(call rep GET /pipelines)" 200
check "pipelines count" "$(j "len(d['items'])")" 4
check "opp enterprise oem" "$(call rep POST /opportunities '' '{"name":"OEM Battery Deal","pipelineType":"ENTERPRISE_OEM","expectedAmount":"1000","currency":"KRW","salesOrgCode":"KR01"}')" 201
check "opp oem type" "$(j "d['pipelineType']")" "ENTERPRISE_OEM"
check "opp filter oem" "$(call rep GET '/opportunities?pipelineType=ENTERPRISE_OEM')" 200
check "opp filter oem found" "$(j "all(i['pipelineType']=='ENTERPRISE_OEM' for i in d['items']) and len(d['items'])>=1")" True
check "dashboard byPipeline" "$(call rep GET /dashboards/pipeline)" 200
check "dashboard has oem" "$(j "any(i['pipelineType']=='ENTERPRISE_OEM' for i in d['byPipeline'])")" True
# 리드 자동 배정 규칙 (리캐치 벤치마킹)
check "routing rule partner 403" "$(call p1 GET /lead-routing-rules)" 403
check "routing rule create" "$(call pmgr POST /lead-routing-rules '' '{"name":"Web Auto","priority":10,"source":"EXHIBITION_E2E","assignMode":"INTERNAL","assignOwnerId":"routed-rep"}')" 201; RID=$(j "d['id']"); RV=$(j "d['version']")
check "routing lead create" "$(call rep POST /leads '' '{"prospectName":"Route Co","source":"EXHIBITION_E2E","salesOrgCode":"KR01"}')" 201; RLD=$(j "d['id']"); RLV=$(j "d['version']")
check "routing lead execute" "$(call pmgr POST /leads/$RLD/auto-route $RLV '{}')" 200
check "routing lead owner" "$(j "d['lead']['ownerId']")" "routed-rep"
check "routing rule deactivate" "$(call pmgr PATCH /lead-routing-rules/$RID $RV '{"active":false}')" 200
# 한국형 영업일보 (세일즈포인트 벤치마킹)
check "daily report create" "$(call rep POST /daily-reports '' "{\"reportDate\":\"$TDAY\",\"salesOrgCode\":\"KR01\",\"summary\":\"고객 미팅 완료\",\"nextPlan\":\"견적 발송\"}")" 201; DR=$(j "d['id']"); DRV=$(j "d['version']")
check "daily report dup 409" "$(call rep POST /daily-reports '' "{\"reportDate\":\"$TDAY\",\"salesOrgCode\":\"KR01\",\"summary\":\"중복\"}")" 409
check "daily report patch" "$(call rep PATCH /daily-reports/$DR $DRV '{"summary":"고객 미팅 및 샘플 협의"}')" 200; DRV=$(j "d['version']")
check "daily report submit" "$(call rep POST /daily-reports/$DR/submit $DRV)" 200; DRV=$(j "d['version']")
check "daily report review" "$(call pmgr POST /daily-reports/$DR/review $DRV '{"comment":"확인했습니다"}')" 200
check "daily report reviewed" "$(j "d['status']")" "REVIEWED"
# 파트너 MDF 신청·승인·집행 증적 워크플로우
check "mdf create usd" "$(call p1 POST /partner/mdf-requests '' '{"title":"2027 Exhibition","campaignType":"EXHIBITION","currency":"USD","requestedAmount":"100","plannedStartDate":"2027-02-01","plannedEndDate":"2027-02-03","salesOrgCode":"KR01","description":"부스 공동 운영"}')" 201; MDF=$(j "d['id']"); MV=$(j "d['version']")
check "mdf fx locked" "$(j "d['requestedAmountKrw']")" "140000.0000"
check "mdf submit" "$(call p1 POST /partner/mdf-requests/$MDF/submit $MV)" 200; MV=$(j "d['version']")
check "mdf approve" "$(call pmgr POST /partner/mdf-requests/$MDF/review $MV '{"decision":"APPROVE","note":"승인"}')" 200; MV=$(j "d['version']")
check "mdf claim" "$(call p1 POST /partner/mdf-requests/$MDF/claim $MV '{"actualSpendAmount":"95","evidenceNote":"영수증 첨부 완료"}')" 200; MV=$(j "d['version']")
check "mdf close" "$(call pmgr POST /partner/mdf-requests/$MDF/close $MV)" 200
check "mdf closed" "$(j "d['status']")" "CLOSED"
# 장기 공급 계약 (Salesforce Mfg Cloud)
check "agreement create" "$(call rep POST /sales-agreements '' '{"agreementNo":"SA-2027-001","erpCustomerId":"'$CUST'","salesOrgCode":"KR01","title":"2027 Battery Supply","startDate":"2027-01-01","endDate":"2027-12-31","targetQuantity":"1000","uom":"EA","currency":"KRW","targetAmount":"50000000"}')" 201; AG=$(j "d['id']"); AGV=$(j "d['version']")
check "agreement dup 409" "$(call rep POST /sales-agreements '' '{"agreementNo":"SA-2027-001","erpCustomerId":"'$CUST'","salesOrgCode":"KR01","title":"Dup","startDate":"2027-01-01","endDate":"2027-12-31","targetQuantity":"100","uom":"EA","currency":"KRW"}')" 409
check "agreement activate" "$(call pmgr POST /sales-agreements/$AG/activate $AGV)" 200; AGV=$(j "d['version']")
check "agreement variance" "$(call rep GET /sales-agreements/$AG/variance)" 200
check "agreement close" "$(call pmgr POST /sales-agreements/$AG/close $AGV)" 200
# 파트너 등급·목표 & 리베이트 읽기 Projection (PRM Phase 4)
check "profile upsert" "$(call pmgr PUT /partner/profiles '' '{"partnerUserId":"p1","tier":"GOLD","fiscalYear":2027,"annualQuotaKrw":"200000000","regionCode":"KR"}')" 200
check "profile list partner" "$(call p1 GET /partner/profiles)" 200
check "profile tier gold" "$(j "[i['tier'] for i in d['items'] if i['partnerUserId']=='p1'][0]")" "GOLD"
check "rebate sync non-admin 403" "$(call pmgr POST /partner/rebates/sync '' '{"partnerUserId":"p1","period":"2027-Q1","currency":"KRW","qualifyingSalesAmount":"10000000","rebateRatePct":"2.5","rebateAmount":"250000","payoutStatus":"CALCULATED"}')" 403
check "rebate sync admin" "$(call admin POST /partner/rebates/sync '' '{"partnerUserId":"p1","period":"2027-Q1","currency":"KRW","qualifyingSalesAmount":"10000000","rebateRatePct":"2.5","rebateAmount":"250000","erpVoucherNo":"V-2027-01","payoutStatus":"PAID"}')" 200
check "rebate list partner" "$(call p1 GET /partner/rebates)" 200
check "rebate voucher" "$(j "d['items'][0]['erpVoucherNo']")" "V-2027-01"
# 한국형 범용 품의·샘플·승인원 (세일즈포인트)
check "approval create" "$(call rep POST /approvals '' '{"category":"SAMPLE","title":"샘플 무상 제공 품의","body":"테스트 샘플 5EA 지원","salesOrgCode":"KR01","requestedAmount":"50000","currency":"KRW"}')" 201; AP=$(j "d['id']"); APV=$(j "d['version']")
check "approval submit" "$(call rep POST /approvals/$AP/submit $APV)" 200; APV=$(j "d['version']")
check "approval approve" "$(call pmgr POST /approvals/$AP/review $APV '{"decision":"APPROVE","comment":"승인 완료"}')" 200
check "approval status approved" "$(j "d['status']")" "APPROVED"
# AI 룰 엔진 인사이트 자동 생성 (Human-in-the-loop)
check "insights generate" "$(call rep POST /insights/generate)" 200
check "insights generate engine" "$(j "d['engine']")" "crm-rule-engine-v1"
# 서비스 요청 SLA 요약·이력, 클레임 Triage·요약, 통합 경영 대시보드
check "sr summary" "$(call rep GET /service-requests/summary)" 200
check "sr summary has total" "$(j "d['total'] >= 1")" True
check "sr sla events" "$(call rep GET /service-requests/$SR/sla-events)" 200
check "sr sla events count" "$(j "len(d['items']) >= 1")" True
check "claim triage create" "$(call agent POST /customer-claims '' '{"erpCustomerId":"'$CUST'","title":"분류 테스트","description":"외관 스크래치","severity":"HIGH"}')" 201; TCL=$(j "d['id']"); TCLV=$(j "d['version']")
check "claim triage" "$(call agent POST /customer-claims/$TCL/triage $TCLV)" 200
check "claim triage status" "$(j "d['status']")" "TRIAGED"
check "claim summary" "$(call rep GET /customer-claims/summary)" 200
check "claim summary triaged" "$(j "d['triagedCount'] >= 1")" True
check "executive dashboard" "$(call rep GET /dashboards/executive)" 200
check "executive has keys" "$(j "all(k in d for k in ('activeAgreements','pendingApprovals','proposedInsights','activeRoutingRules'))")" True
# CRM / PRM 대시보드 통합 집계 API
check "crm dashboard" "$(call rep GET /dashboards/crm-overview)" 200
check "crm dashboard keys" "$(j "all(k in d for k in ('kpis','leadFunnel','leadSources','pipelineStages','forecastTrend','teamPerformance','recentLeads','recentOpportunities','recentActivities'))")" True
check "prm dashboard" "$(call pmgr GET /dashboards/prm-overview)" 200
check "prm dashboard keys" "$(j "all(k in d for k in ('kpis','dealFunnel','assignments','quotes','mdf','partnerBoard','recentDeals','recentRebates'))")" True
check "prm dashboard partner" "$(call p1 GET /dashboards/prm-overview)" 200
# ADR-CRM-001 통합 거래처 마스터 (Customer / Partner / BOTH + MDM PARTNER 역할 수신)
check "unified accounts all" "$(call rep GET /accounts)" 200
check "unified accounts role update" "$(call pmgr PATCH /accounts/$CUST/roles '' '{"isCustomer":true,"isPartner":true,"customerSegment":"ENTERPRISE_OEM","partnerTier":"GOLD","partnerChannelType":"RESELLER"}')" 200
check "unified accounts filter both" "$(call rep GET '/accounts?role=BOTH')" 200
check "unified accounts both found" "$(j "any(i['erpCustomerId']=='$CUST' and i['isBoth'] for i in d['items'])")" True
check "unified account detail rel" "$(call rep GET /accounts/$CUST)" 200
check "unified account isPartner" "$(j "d['relationship']['isPartner']")" True
PTNR_ONLY=0193a000-0000-7000-8000-0000000000f9
check "mdm partner only event" "$(call admin POST /internal/events '' "{\"specversion\":\"1.0\",\"id\":\"$(python -c 'import uuid;print(uuid.uuid4())')\",\"source\":\"/domains/mdm\",\"type\":\"com.ax.mdm.partner.created.v1\",\"time\":\"2027-01-01T12:00:00Z\",\"datacontenttype\":\"application/json\",\"data\":{\"companyCode\":\"C100\",\"id\":\"$PTNR_ONLY\",\"partnerCode\":\"PTN-001\",\"partnerName\":\"Partner Only Co\",\"status\":\"ACTIVE\",\"countryCode\":\"KR\",\"roles\":[{\"role\":\"PARTNER\",\"currency\":\"KRW\",\"isActive\":true}]}}")" 200
check "unified accounts filter partner" "$(call rep GET '/accounts?role=PARTNER')" 200
check "unified accounts partner found" "$(j "any(i['erpCustomerId']=='$PTNR_ONLY' and i['isPartner'] for i in d['items'])")" True
# MDM 데이터 품질·중복 탐지·담당자 병합
check "mdm quality" "$(call rep GET /mdm/quality)" 200
check "mdm quality keys" "$(j "all(k in d for k in ('accounts','contacts','items','userProfilesCached','recentAudits'))")" True
check "mdm dup contact 1" "$(call rep POST /contacts '' '{"fullName":"Dup A","email":"dup-merge@ax.test","salesOrgCode":"KR01"}')" 201; DC1=$(j "d['id']")
check "mdm dup contact 2" "$(call rep POST /contacts '' '{"fullName":"Dup B","email":"DUP-MERGE@ax.test","salesOrgCode":"KR01"}')" 201; DC2=$(j "d['id']")
check "mdm duplicates" "$(call rep GET /mdm/duplicates)" 200
check "mdm duplicates found" "$(j "any(i['matchKey']=='dup-merge@ax.test' and i['count']==2 for i in d['contacts'])")" True
check "mdm merge contacts" "$(call pmgr POST /mdm/contacts/merge '' "{\"masterContactId\":\"$DC1\",\"duplicateContactId\":\"$DC2\"}")" 200
check "mdm merge status" "$(j "d['status']")" "MERGED"
# FX 일괄 CSV 업로드 및 ERP 환율 인터페이스 동기화
check "fx import non-admin 403" "$(call pmgr POST /exchange-rates/import '' '{"rows":[{"currency":"JPY","rateDate":"'$TDAY'","rateToKrw":"9.5"}]}')" 403
check "fx import admin" "$(call admin POST /exchange-rates/import '' '{"rows":[{"currency":"JPY","rateDate":"'$TDAY'","rateToKrw":"9.5"},{"currency":"KRW","rateDate":"'$TDAY'","rateToKrw":"1"}]}')" 200
check "fx import counts" "$(j "(d['applied'], d['skippedKrw'])")" "(1, 1)"
check "fx sync erp payload" "$(call admin POST /exchange-rates/sync-erp '' '{"rows":[{"currency":"CNY","rateDate":"'$TDAY'","rateToKrw":"195.25"}]}')" 200
check "fx sync erp applied" "$(j "d['source']+' '+str(d['applied'])")" "ERP_SYNC 1"
# B2B To-Be Manual Phase 1~4: KPI·Sales Meeting·영업리포트·BANT·Stage 체크리스트·My Task·MDM 3대 지표
check "mdm quality scores" "$(call rep GET /mdm/quality)" 200
check "mdm quality scores keys" "$(j "all(k in d['scores'] for k in ('completeness','validity','accuracy'))")" True
check "kpi target set" "$(call pmgr PUT /kpis/targets '' '{"kpiCode":"LEAD_CREATED_CNT","period":"2027-01","targetValue":50,"warnThresholdPct":80}')" 200
check "kpi summary" "$(call rep GET '/kpis/summary?period=2027-01')" 200
check "kpi summary has items" "$(j "len(d['items']) >= 7 and all('status' in i for i in d['items'])")" True
check "kpi trend" "$(call rep GET '/kpis/LEAD_CREATED_CNT/trend?year=2027')" 200
check "kpi trend 12 months" "$(j "len(d['months']) == 12")" True
check "sales meeting" "$(call rep GET /sales-meeting)" 200
check "sales meeting keys" "$(j "all(k in d for k in ('stages','topDeals','winLoss'))")" True
check "win loss codes" "$(call rep GET /win-loss-codes)" 200
check "win loss codes count" "$(j "len(d['items']) == 14")" True
check "report generate" "$(call rep POST /reports '' '{"reportType":"WEEKLY_PIPELINE","title":"주간 파이프라인 리포트","periodFrom":"2027-01-01","periodTo":"2027-01-07","executiveSummary":"정상 진행"}')" 201; RPT=$(j "d['id']"); RPTV=$(j "d['version']")
check "report publish" "$(call pmgr POST /reports/$RPT/publish $RPTV)" 200
check "report published status" "$(j "d['status']")" "PUBLISHED"
check "report list" "$(call rep GET /reports)" 200
check "bant lead create" "$(call rep POST /leads '' '{"prospectName":"BANT Test Co","salesOrgCode":"KR01"}')" 201; BLD=$(j "d['id']")
check "bant evaluate hot" "$(call rep POST /leads/$BLD/bant '' '{"need":true,"budget":true,"timing":"WITHIN_6M","partnerContactIntention":true}')" 200
check "bant grade hot" "$(j "d['grade']+' '+str(d['score'])")" "HOT 4"
check "opp activities seed" "$(call rep GET /opportunities/$OPP/activities)" 200
check "opp activities count" "$(j "len(d['items']) == 15")" True; ACT=$(j "d['items'][0]['id']")
check "opp activity complete" "$(call rep POST /opportunities/$OPP/activities/$ACT/complete '' '{"status":"DONE","resultNote":"완료"}')" 200
check "opp activity status" "$(j "d['status']")" "DONE"
check "my tasks" "$(call rep GET /my-tasks)" 200
# MDM 영업 기준정보(KPI 목표·Win/Loss 코드·Stage 체크리스트 템플릿) 등록·수정·삭제
check "kpi targets list" "$(call rep GET /kpis/targets)" 200
KTI=$(j "d['items'][0]['id']")
check "kpi target delete" "$(call pmgr DELETE /kpis/targets/$KTI)" 200
check "wl code upsert" "$(call pmgr PUT /win-loss-codes '' '{"code":"WIN_CUSTOM","group":"WIN","factor":"INTERNAL","label":"커스텀 수주 사유","sortOrder":200,"isActive":true}')" 200
WLI=$(j "d['id']")
check "wl code delete" "$(call pmgr DELETE /win-loss-codes/$WLI)" 200
check "stage templates list" "$(call rep GET /stage-templates)" 200
check "stage templates count" "$(j "len(d['items']) == 15")" True
check "stage template upsert" "$(call pmgr PUT /stage-templates '' '{"stage":"PROPOSAL","activityCode":"CUSTOM_CHECK","title":"커스텀 점검","responsibility":"INTERNAL","isExitRequired":false,"sortOrder":200,"isActive":true}')" 200
STI=$(j "d['id']")
check "stage template delete" "$(call pmgr DELETE /stage-templates/$STI)" 200
echo "RESULT pass=$PASS fail=$FAIL"
[ "$FAIL" -eq 0 ]
