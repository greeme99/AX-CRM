// AX-CRM 사용자 가이드 데이터(STD-UI-10): E2E 시나리오 · Playbook · 사용설명서.
// 2027-01-01 개발 환경 실제 화면에서 따라 해 확인한 내용만 '통과·수정됨'으로 적는다.

const L = (label, tab) => ({ label, tab });
const LEADS = L('Lead 관리', 'leads');
const OPP = L('Opportunity', 'opportunities');
const FC = L('물량 전망', 'forecasts');
const CONTACTS = L('고객 정보', 'contacts');
const DAILY = L('영업일보', 'daily');
const REQ = L('서비스 요청', 'requests');
const CLAIMS = L('고객 클레임', 'claims');
const ANALYTICS = L('영업 분석', 'analytics');
const RATES = L('환율', 'rates');
const PARTNER = L('파트너', 'partner');

const e2e = (id, division, title, path, steps, expected, actual, status) => ({ id, division, title, path, steps, expected, actual, status });

export const E2E = [
  e2e('E2E-01', '영업', 'Lead 등록 → 적격 → Opportunity 전환', [LEADS, OPP],
    ['Lead 를 등록한다.', '검토 시작, 적격 순서로 판정한다.', '전환에서 ERP 고객과 기회명을 넣는다.'],
    'Lead 가 CONVERTED 가 되고 Opportunity 가 생긴다.',
    '확인. 수정: 고객 UUID 직접 입력을 이름 선택으로, 끝난 Lead 의 판정 버튼 숨김.', '수정됨'),
  e2e('E2E-02', '영업', 'Opportunity 단계 진행 → 수주 → ERP 인계', [OPP],
    ['단계 변경으로 DISCOVERY, PROPOSAL, NEGOTIATION, WON 을 거친다.', 'ERP 인계를 요청한다.'],
    '확률 100%, ERP 인계 상태 PENDING.',
    '확인. 수정: 허용되지 않는 동작의 실패 사유가 화면에 보이지 않던 문제. ERP 의 수락까지는 시험하지 않았다.', '수정됨'),
  e2e('E2E-03', '영업', '환율 · 장기 공급 계약 · 물량 전망', [RATES, FC],
    ['USD 환율을 등록한다.', '장기 공급 계약을 등록하고 활성화한다.', '월별 물량 전망을 등록하고 제출한다.'],
    '계약 ACTIVE, 전망 SUBMITTED.',
    '확인. 수정: 품목 UUID 직접 입력, 목록의 UUID 표시, 제출 후 화면이 갱신되지 않던 문제.', '수정됨'),
  e2e('E2E-04', '고객', '담당자 · 활동 기록 · Account 360', [CONTACTS],
    ['담당자를 고객에 연결해 등록한다.', '활동을 기록한다.', 'Account 360 을 연다.'],
    '고객 요약과 타임라인이 보인다.',
    '확인. 수정: 타임라인이 항상 "기록이 없습니다"로 보이던 문제.', '수정됨'),
  e2e('E2E-05', '영업관리', '영업일보 · 품의 결재', [DAILY],
    ['일보를 작성해 제출하고 검토한다.', '샘플 품의를 작성해 상신하고 승인한다.'],
    '일보 REVIEWED, 품의 APPROVED.',
    '확인. 남은 점: 작성자가 자기 일보를 검토하고 자기 품의를 승인할 수 있다.', '통과'),
  e2e('E2E-06', '파트너', 'Deal 등록 → 심사 → 전환 → 견적', [PARTNER],
    ['Deal 을 등록한다.', '심사에서 승인과 보호 기한을 넣는다.', 'Opportunity 로 전환하고 견적을 작성한다.'],
    'Deal CONVERTED, 견적 DRAFT.',
    '확인. 견적 품목은 품목코드로 적을 수 있게 고쳤다. 파트너 계정의 Lead 수락·MDF 는 시험하지 않았다.', '수정됨'),
  e2e('E2E-07', '서비스', '서비스 요청 접수 → 배정 → 해결 → 종결', [REQ],
    ['요청을 접수한다.', '큐와 담당자를 배정한다.', '상태 변경(IN_PROGRESS), 해결, 종결한다.'],
    'CLOSED 가 되고 SLA 이력이 남는다.',
    '확인. 수정: 상태와 맞지 않는 버튼 숨김.', '수정됨'),
  e2e('E2E-08', '서비스', '고객 클레임 → 분류 → QMS 이관', [CLAIMS],
    ['클레임을 접수한다.', '분류(Triage) 후 QMS 이관한다.'],
    'REFERRED_TO_QMS 가 된다.',
    '확인. 수정: 이관 실패가 조용히 무시되던 문제. QMS 회신 뒤 종결은 시험하지 않았다.', '수정됨'),
  e2e('E2E-09', '분석', '영업 분석 · AI 제안 검토', [ANALYTICS],
    ['AI 인사이트 분석을 실행한다.', '제안 한 건을 수용한다.'],
    '제안이 생성되고 사람이 수용해야 반영된다.',
    '규칙 엔진 제안 2건 생성과 수용 확인.', '통과'),
  e2e('E2E-10', '외부 연동', 'ERP 수주 수락 · SCM 전망 반영 · QMS 회신', [OPP, FC, CLAIMS],
    ['ERP 인계, 전망 제출, QMS 이관의 상대 시스템 응답을 확인한다.'],
    '인계 ACCEPTED, 전망 PUBLISHED, 클레임 RESPONSE_READY.',
    '시험하지 않았다. 전망의 품목 값이 CRM 내부 키로 전달되는지 SCM 쪽 확인이 필요하다.', '미확인'),
];

const pb = (id, question, path, prep, steps, check, meaning, decision, tips) => ({ id, question, path, prep, steps, check, more: [['의미', meaning], ['의사결정', decision], ['현장 착안점', tips]] });

export const PLAYBOOKS = [
  {
    id: 'crm-verified', code: 'Playbook-01', title: '현장에서 바로 따라 하는 3가지',
    summary: '실제 화면에서 확인한 신규 문의·서비스 요청·품질 클레임 대응 순서입니다.',
    audience: '영업 담당·관리자, 서비스 관리자',
    chapters: [
      { id: 'sales', title: '1. 새 문의가 들어왔을 때', intro: 'Lead 를 기회로 바꾸고 단계를 진행합니다.', cases: [
        pb('CRM-V01', '전시회에서 문의를 받았다. 영업 기회로 어떻게 관리하나?', [LEADS, OPP],
          [['시작 상태', '영업 역할(crm:sales-manager 또는 sales-representative)이 있다.']],
          ['+ Lead 등록으로 잠재 고객명, 담당자, 유입 경로를 넣는다.', '검토 시작을 누르고 적격으로 판정한다.', '전환에서 ERP 고객, 기회명, 예상 금액을 넣는다.', 'Opportunity 에서 단계 변경으로 DISCOVERY 이후 단계를 진행한다.'],
          'Lead 가 CONVERTED 이고 Opportunity 에 기회가 보인다.', '적격 판정 전에는 기회로 만들지 않습니다.', '예산·시기가 없으면 부적격 사유를 남깁니다.', ['수주(WON)가 되어야 ERP 인계를 요청할 수 있습니다.']),
      ] },
      { id: 'service', title: '2. 고객이 지원을 요청했을 때', intro: '접수하고 SLA 안에 해결합니다.', cases: [
        pb('CRM-V02', '고객이 긴급 지원을 요청했다. 접수부터 종결까지 어떻게 하나?', [REQ],
          [['시작 상태', 'crm:service-manager 또는 service-agent 역할이 있다.']],
          ['+ 서비스 요청 접수에서 고객, 제목, 내용, 우선순위를 넣는다.', '배정에서 큐와 담당자 ID를 넣는다.', '상태 변경으로 IN_PROGRESS 를 고른다.', '해결에서 해결 코드와 내용을 남긴다.', '종결을 누른다.'],
          '상태가 CLOSED 이고 SLA 이력에 배정·해결이 남는다.', '우선순위가 응답·해결 기한을 정합니다.', 'SLA 초과가 보이면 담당을 다시 정합니다.', ['담당자 ID 는 아직 직접 입력합니다.']),
      ] },
      { id: 'claim', title: '3. 품질 클레임이 접수됐을 때', intro: '분류해 QMS 로 넘깁니다.', cases: [
        pb('CRM-V03', '제품 과열 클레임이 왔다. 품질 조사로 어떻게 넘기나?', [CLAIMS],
          [['시작 상태', 'crm:service-manager 역할이 있다.']],
          ['+ 클레임 접수에서 고객, 제품, 제목, 내용, 심각도를 넣는다.', '분류(Triage)를 누른다.', 'QMS 이관을 누른다.'],
          '상태가 REFERRED_TO_QMS 이다.', '원인 분석은 QMS 가 정본이며 CRM 은 고객 회신을 관리합니다.', '회신 준비(RESPONSE_READY)가 되면 회신 내용을 적고 종결합니다.', ['안전 관련이면 심각도를 CRITICAL 로 올립니다.']),
      ] },
    ],
  },
];

const man = (id, title, purpose, path, steps, terms, knowledge) => ({ id, title, purpose, path, steps, terms, knowledge });

export const MANUAL = [
  man('man-leads', 'Lead 관리', '잠재 고객을 접수하고 적격 여부를 가린다.', [LEADS],
    ['+ Lead 등록', '검토 시작 → 적격 또는 부적격', '적격 Lead 는 전환, 필요하면 자동·파트너 배정'],
    [['Lead', '아직 거래처로 확정되지 않은 잠재 고객']], ['버튼은 현재 상태에서 할 수 있는 것만 보인다.']),
  man('man-opp', 'Opportunity 파이프라인', '영업 기회의 단계와 금액을 관리한다.', [OPP],
    ['파이프라인을 고르고 표 또는 칸반으로 본다.', '단계 변경', '수주 후 ERP 인계'],
    [['KRW 환산', '등록 환율로 계산해 고정한 원화 금액']], ['외화 기회는 환율이 먼저 등록되어야 한다.']),
  man('man-fc', '물량 전망·장기 공급 계약', '월별 수요 전망과 연간 계약 달성률을 본다.', [FC],
    ['장기 공급 계약 등록·활성화', '월별 전망 등록 후 제출', '달성률 확인'],
    [['SCM 상태', '전망이 공급계획에 반영됐는지 나타낸다']], ['제출한 전망은 Revision 으로만 바꾼다.']),
  man('man-contacts', '고객 정보·타임라인', '담당자와 고객 활동 이력을 관리한다.', [CONTACTS],
    ['+ 담당자 등록', '활동 기록', 'Account 360 에서 계층·타임라인 확인'],
    [['Account 360', '한 거래처의 요약, 계층, 타임라인']], ['거래처 원장은 ERP·MDM 이 정본이다.']),
  man('man-daily', '영업일보·품의', '일일 활동을 보고하고 샘플·할인 품의를 결재받는다.', [DAILY],
    ['일보 작성 → 제출 → 검토', '품의 작성 → 상신 → 승인·반려'],
    [['상신', '결재를 올리는 것']], ['검토·승인은 영업 관리자 역할이 필요하다.']),
  man('man-req', '서비스 요청·SLA', '고객 지원 요청을 기한 안에 처리한다.', [REQ],
    ['접수 → 배정 → 상태 변경 → 해결 → 종결', 'SLA 이력 확인'],
    [['SLA', '우선순위별 응답·해결 기한']], ['CRITICAL 은 응답 1시간, 해결 8시간이다.']),
  man('man-claims', '고객 클레임', '품질 클레임을 분류해 QMS 로 넘기고 회신한다.', [CLAIMS],
    ['접수 → 분류 → QMS 이관', '회신 준비 상태에서 종결'],
    [['QMS 이관', '품질 조사를 품질 시스템에 요청']], ['QMS 이관은 service-manager 또는 quality-liaison 만 할 수 있다.']),
  man('man-analytics', '영업 분석·AI 제안', '파이프라인·서비스 지표와 규칙 기반 제안을 검토한다.', [ANALYTICS],
    ['지표 확인', 'AI 인사이트 실행 후 수용·거절', 'CSV 내보내기'],
    [['가중 금액', '예상 금액 × 확률']], ['제안은 사람이 승인해야 한다.']),
  man('man-rates', '환율 관리', 'KRW 기준 일자별 환율을 등록한다.', [RATES],
    ['+ 환율 등록'], [['1 통화당 KRW', '외화 1단위의 원화 값']], ['등록·수정은 crm:admin 만 가능하고, 이미 저장한 금액은 바뀌지 않는다.']),
  man('man-partner', '파트너', '파트너 Deal 보호, Lead 배정, 견적, MDF 를 관리한다.', [PARTNER],
    ['Deal 등록 → 심사 → 전환', '견적 작성: 한 줄에 "품목코드, 수량, 단가"', 'MDF 신청과 증적 제출'],
    [['MDF', '파트너 마케팅 지원금'], ['보호 기한', '다른 파트너가 같은 건을 가져가지 못하는 기간']], ['승인된 견적만 ERP 주문 인계를 요청할 수 있다.']),
];
