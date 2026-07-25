# AX-CRM E2E 시나리오

## E2E-CRM-001 신규 Lead에서 ERP 인계

1. 영업 담당자가 신규 Lead와 Contact 정보를 등록한다.
2. Lead를 QUALIFYING, QUALIFIED로 전환한다.
3. Lead 전환이 Contact와 Opportunity를 원자 생성한다.
4. ERP Customer ID가 없으면 Handoff가 409로 거부된다.
5. ERP Customer ID 연결 후 Opportunity를 WON으로 판정한다.
6. 별도 Handoff 요청이 Outbox Event를 만들고 ERP 결과 ID를 상관관계로 저장한다.

검증은 중복 전환 방지, 회사 경계, WON과 ERP 완료 상태 분리, 재시도 멱등성이다.

## E2E-CRM-002 기존 고객 Customer 360

1. ERP Customer Projection과 기존 Contact를 연결한다.
2. CRM Interaction을 기록한다.
3. ERP 수주·Invoice와 WMS Goods Issue Event를 수신한다.
4. Account Timeline에서 원본 시스템·외부 ID·발생시각과 함께 조회한다.

검증은 외부 DB FK 부재, 중복·역순 Event 안전성, 원본 우선 Reconciliation이다.

## E2E-CRM-003 Service Request와 SLA

1. 서비스 담당자가 우선순위와 Queue를 가진 요청을 접수한다.
2. TRIAGED 후 담당자를 배정하고 IN_PROGRESS로 전환한다.
3. WAITING_CUSTOMER 구간과 SLA 시각 변경을 이력으로 보존한다.
4. 해결 증적과 Resolution Code를 기록한 뒤 RESOLVED, CLOSED로 전환한다.

검증은 잘못된 상태전이 차단, SLA 위반 이력, 재오픈 권한, 감사로그다.

## E2E-CRM-004 고객 Claim과 QMS

1. CRM이 제품·고객 상관 ID와 함께 Claim을 접수한다.
2. 품질 Claim으로 분류하고 QMS 인계 Event를 발행한다.
3. QMS Case ID와 고객 안내용 상태 Event를 수신한다.
4. CRM은 NCR·CAPA·8D 내부 데이터를 수정하거나 복제하지 않는다.
5. 고객 회신 증적을 기록하고 Claim을 종료한다.

검증은 CRM·QMS 소유권, 멱등 수신, 상관관계, 개인정보 최소화다.

## E2E-CRM-005 AI Insight

1. 승인된 Interaction Snapshot으로 요약·다음 행동 Insight를 비동기 요청한다.
2. 모델 버전·입력 참조·신뢰도와 함께 PROPOSED 상태로 저장한다.
3. 수락 전 Opportunity·담당자·고객 응답이 바뀌지 않음을 확인한다.
4. 사용자가 Insight를 ACCEPTED 또는 REJECTED 처리하고 감사증적을 남긴다.

검증은 Human-in-the-loop, 민감정보 최소화, AI Platform 미가동 시 운영 차단이다.

## E2E-CRM-006 장애와 복구

1. ERP 또는 QMS Adapter Timeout을 발생시킨다.
2. 같은 correlation ID로 재시도한다.
3. 중복 Event와 역순 Version을 전달한다.
4. Outbox 적체·Inbox 중복·Reconciliation Queue를 확인한다.

검증은 데이터 중복 없음, 유실 없음, 원본 상태 불변, 운영 재처리 가능성이다.
