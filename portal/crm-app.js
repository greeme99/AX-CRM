// AX-CRM 포털 업무 화면 로직: 6개 메뉴의 목록·등록·상태 전이를 CRM API로 처리한다.
import { api, login, start } from './crm-sso.js';

const $ = (sel) => document.querySelector(sel);
const statusEl = $('#status');
const say = (msg, err = false) => { statusEl.textContent = msg; statusEl.classList.toggle('err', err); };

// 서버 데이터는 항상 textContent로만 넣어 스크립트 삽입을 막는다.
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'onclick') node.addEventListener('click', v);
    else node.setAttribute(k, v);
  }
  for (const c of children) node.append(c instanceof Node ? c : document.createTextNode(c ?? ''));
  return node;
}

// 서버 시각(UTC ISO)은 브라우저 현지 시각 'YYYY-MM-DD HH:mm'으로 보여준다(sv-SE 로캘이 ISO 형식과 같은 순서).
const localTime = (v) => { const d = new Date(v); return Number.isNaN(d.getTime()) ? String(v) : d.toLocaleString('sv-SE', { hour12: false }).slice(0, 16); };
const fmt = (v) => (v === null || v === undefined ? '' : String(v).length > 19 && /T\d\d:/.test(v) ? localTime(v) : String(v));
const pill = (s) => el('span', { class: `pill ${/WON|CONVERTED|RESOLVED|CLOSED|ACCEPTED|QUALIFIED/.test(s) ? 'ok' : /LOST|DISQUALIFIED|REJECTED/.test(s) ? 'err' : 'info'}` }, s);

// ---------- 공통 입력 대화상자 ----------
const dialog = $('#form-dialog');
let submitHandler = null;
$('#form-cancel').addEventListener('click', () => dialog.close());
$('#form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const values = {};
  for (const input of $('#form-fields').querySelectorAll('[name]')) {
    const v = input.value.trim();
    if (v === '') continue;
    values[input.name] = input.dataset.type === 'number' ? Number(v) : v;
  }
  try { await submitHandler(values); dialog.close(); } catch (err) { $('#form-error').textContent = err.message; }
});

function ask(title, fields, onSubmit) {
  $('#form-title').textContent = title;
  $('#form-error').textContent = '';
  const box = $('#form-fields');
  box.replaceChildren();
  for (const f of fields) {
    const id = `f-${f.name}`;
    box.append(el('label', { for: id }, `${f.label}${f.required ? ' *' : ''}`));
    const input = f.options
      ? el('select', { id, name: f.name, class: 'input-text' }, ...f.options.map((o) => el('option', { value: o }, o)))
      : el(f.multiline ? 'textarea' : 'input', { id, name: f.name, class: 'input-text', type: f.type === 'number' ? 'number' : f.type || 'text', 'data-type': f.type || 'text' });
    if (f.required) input.setAttribute('required', '');
    if (f.value) input.value = f.value;
    box.append(input);
  }
  submitHandler = async (values) => { await onSubmit(values); await render(current); say(`${title} 완료`); };
  dialog.showModal();
}

// ---------- 목록 화면 정의 ----------
const PRIORITY = ['LOW', 'NORMAL', 'HIGH', 'CRITICAL'];
const now = () => new Date().toISOString();
let forecastFilters = {};

function table(rows, columns, actions) {
  if (!rows.length) return el('p', { class: 'status-line' }, '등록된 데이터가 없습니다');
  const head = el('tr', {}, ...columns.map(([, label]) => el('th', {}, label)), el('th', {}, '작업'));
  const body = rows.map((r) => el('tr', {},
    ...columns.map(([key]) => el('td', {}, key === 'status' || key === 'stage' ? pill(r[key]) : fmt(r[key]))),
    el('td', {}, el('div', { class: 'row-actions' }, ...actions(r).map(([label, fn]) => el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => fn(r) }, label))))));
  return el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' }, el('thead', {}, head), el('tbody', {}, ...body)));
}

function card(title, body, ...buttons) {
  return el('div', { class: 'ep-card' }, el('div', { class: 'ep-card-title' }, el('h2', {}, title), el('div', { class: 'toolbar' }, ...buttons)), body);
}
const button = (label, fn) => el('button', { type: 'button', class: 'btn btn-primary', onclick: fn }, label);
const isAdmin = () => window.AX_USER?.roles?.includes('crm:admin');
const hasRole = (...roles) => roles.some((r) => window.AX_USER?.roles?.includes(r));
const isManager = () => hasRole('crm:sales-manager', 'crm:admin', 'platform:executive');
// 파트너 전용 사용자는 Lead·Opportunity 등 내부 메뉴 권한이 없어 [파트너] 메뉴로 시작한다.
const isPartnerOnly = () => hasRole('crm:partner-sales') && !hasRole('crm:sales-representative', 'crm:sales-manager', 'crm:admin', 'platform:executive');
// 외화 저장 시 환율 미등록(422)이면 관리자 등록이 필요함을 안내한다.
const fxHint = (request) => request.catch((err) => {
  throw /Exchange rate not found/.test(err.message) ? new Error('환율 미등록: 관리자가 [환율] 메뉴에서 해당 통화의 KRW 환율을 먼저 등록해야 합니다') : err;
});

const views = {
  leads: { menu: 'Lead', async draw() {
    const page = await api('/leads?size=100');
    return card('Lead 관리', table(page.items, [['prospectName', '잠재 고객'], ['contactName', '담당자'], ['source', '유입 경로'], ['status', '상태'], ['updatedAt', '수정']], (r) => [
      ['검토 시작', () => ask('Lead 검토 시작', [{ name: 'reason', label: '메모' }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'START', ...v } }))],
      ['적격', () => ask('Lead 적격 판정', [{ name: 'reason', label: '사유' }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'QUALIFY', ...v } }))],
      ['부적격', () => ask('Lead 부적격 판정', [{ name: 'reason', label: '사유', required: true }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'DISQUALIFY', ...v } }))],
      ['전환', () => ask('Opportunity 전환', [
        { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)' }, { name: 'opportunityName', label: '기회명', required: true },
        { name: 'expectedAmount', label: '예상 금액' }, { name: 'currency', label: '통화', value: 'KRW', required: true }, { name: 'expectedCloseDate', label: '예상 종결일', type: 'date' },
      ], (v) => fxHint(api(`/leads/${r.id}/convert`, { method: 'POST', version: r.version, body: v })))],
      ...(isManager() ? [['파트너 배정', () => ask('파트너 Lead 배정', [
        { name: 'assigneeId', label: '파트너 사용자 ID', required: true },
        { name: 'acceptBy', label: '수락 기한', type: 'datetime-local', required: true },
      ], (v) => api(`/partner/leads/${r.id}/assign`, { method: 'POST', version: r.version, body: { ...v, acceptBy: new Date(v.acceptBy).toISOString() } }))]] : []),
    ]), button('+ Lead 등록', () => ask('Lead 등록', [
      { name: 'prospectName', label: '잠재 고객명', required: true }, { name: 'contactName', label: '담당자명' },
      { name: 'email', label: '이메일', type: 'email' }, { name: 'phone', label: '전화' }, { name: 'source', label: '유입 경로' }, { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => api('/leads', { method: 'POST', body: v }))));
  } },

  opportunities: { menu: 'Opportunity', async draw() {
    const page = await api('/opportunities?size=100');
    return card('Opportunity 파이프라인', table(page.items, [['name', '기회명'], ['stage', '단계'], ['expectedAmount', '예상 금액'], ['currency', '통화'], ['fxRate', '환율'], ['fxRateDate', '환율일'], ['expectedAmountKrw', 'KRW 환산'], ['probability', '확률(%)'], ['handoffStatus', 'ERP 인계']], (r) => [
      ['단계 변경', () => ask('단계 변경', [{ name: 'stage', label: '단계', options: ['DISCOVERY', 'PROPOSAL', 'NEGOTIATION', 'WON', 'LOST'] }, { name: 'reason', label: '사유' }],
        (v) => api(`/opportunities/${r.id}/stage`, { method: 'POST', version: r.version, body: v }))],
      ['ERP 인계', () => ask('ERP 인계 요청', [{ name: 'handoffType', label: '인계 유형', options: ['SALES_ORDER'] }, { name: 'note', label: '메모' }],
        (v) => api(`/opportunities/${r.id}/handoff`, { method: 'POST', version: r.version, body: v }))],
    ]), button('+ Opportunity 등록', () => ask('Opportunity 등록', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'name', label: '기회명', required: true },
      { name: 'expectedAmount', label: '예상 금액' }, { name: 'currency', label: '통화', value: 'KRW', required: true },
      { name: 'probability', label: '확률(%)', type: 'number' }, { name: 'expectedCloseDate', label: '예상 종결일', type: 'date' }, { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => fxHint(api('/opportunities', { method: 'POST', body: v })))));
  } },

  forecasts: { menu: '물량 전망', async draw() {
    const query = new URLSearchParams(forecastFilters).toString();
    const suffix = query ? `&${query}` : '';
    const [page, summary] = await Promise.all([api(`/sales-forecasts?size=100${suffix}`), api(`/sales-forecasts/summary${query ? `?${query}` : ''}`)]);
    const history = el('div', {});
    const fields = (r = {}) => [
      { name: 'pipelineType', label: '파이프라인', options: ['STANDARD', 'OEM_PART', 'CHANNEL', 'PROCUREMENT'], value: r.pipelineType || 'STANDARD', required: true },
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', value: r.erpCustomerId || '', required: true },
      { name: 'itemId', label: '품목 ID (UUID)', value: r.itemId || '', required: true },
      { name: 'opportunityId', label: 'Opportunity ID (UUID)', value: r.opportunityId || '' },
      { name: 'forecastMonth', label: '전망 월 (YYYY-MM-01)', value: r.forecastMonth || `${new Date().toISOString().slice(0, 7)}-01`, required: true },
      { name: 'quantity', label: '수량', value: r.quantity || '', required: true },
      { name: 'uom', label: '단위', value: r.uom || 'EA', required: true },
      { name: 'salesOrgCode', label: '영업 조직 코드', value: r.salesOrgCode || '' },
      { name: 'businessUnitCode', label: '사업부 코드', value: r.businessUnitCode || '' },
      { name: 'notes', label: '메모', value: r.notes || '', multiline: true },
    ];
    const showHistory = async (r) => {
      const result = await api(`/sales-forecasts/${r.id}/revisions`);
      history.replaceChildren(card(`Forecast 이력 · ${fmt(r.itemId)}`, table(result.items, [
        ['status', '상태'], ['forecastMonth', '전망 월'], ['quantity', '수량'], ['ownerId', '작성자'], ['updatedAt', '수정'],
      ], () => [])));
    };
    const filter = () => ask('Forecast 조회 필터', [
      { name: 'forecastMonthFrom', label: '시작 월', type: 'date', value: forecastFilters.forecastMonthFrom || '' },
      { name: 'forecastMonthTo', label: '종료 월', type: 'date', value: forecastFilters.forecastMonthTo || '' },
      { name: 'pipelineType', label: '파이프라인', options: ['', 'STANDARD', 'OEM_PART', 'CHANNEL', 'PROCUREMENT'], value: forecastFilters.pipelineType || '' },
      { name: 'scmStatus', label: 'SCM 상태', options: ['', 'PENDING', 'PUBLISHED', 'REJECTED'], value: forecastFilters.scmStatus || '' },
    ], (v) => { forecastFilters = v; });
    const list = card('월별 물량 전망', table(page.items, [
      ['forecastMonth', '전망 월'], ['pipelineType', '파이프라인'], ['erpCustomerId', '거래처'], ['itemId', '품목'], ['quantity', '전망 수량'], ['actualQuantity', '수주 실적'], ['shippedQuantity', '출하 실적'], ['uom', '단위'], ['status', '상태'], ['scmStatus', 'SCM 상태'],
    ], (r) => [
      ['이력', () => showHistory(r)],
      ...(r.status === 'DRAFT' ? [['제출', () => api(`/sales-forecasts/${r.id}/submit`, { method: 'POST', version: r.version })]] : []),
      ...(r.status === 'SUBMITTED' ? [['Revision', () => ask('제출 Forecast 대체', fields(r), (v) => api(`/sales-forecasts/${r.id}/supersede`, { method: 'POST', version: r.version, body: v }))]] : []),
    ]), button('조회 필터', filter), button('필터 초기화', () => { forecastFilters = {}; render(current); }), button('+ 물량 전망 등록', () => ask('물량 전망 등록', fields(), (v) => api('/sales-forecasts', { method: 'POST', body: v }))));
    const monthly = card('월별 Forecast·ERP 실적 집계', table(summary.items, [
      ['forecastMonth', '전망 월'], ['pipelineType', '파이프라인'], ['uom', '단위'], ['quantity', '전망 수량'], ['actualQuantity', '수주 실적'], ['shippedQuantity', '출하 실적'], ['varianceQuantity', '전망-수주 차이'], ['shipmentVarianceQuantity', '전망-출하 차이'], ['recordCount', '건수'],
    ], () => []));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, list, monthly, history);
  } },

  contacts: { menu: '고객 정보', async draw() {
    const { items: contacts } = await api('/contacts?size=100'); // 페이지 응답(e5b30bf)
    const timeline = el('div', {});
    const showAccount = async (r) => {
      const [account, items] = await Promise.all([api(`/accounts/${r.erpCustomerId}`), api(`/accounts/${r.erpCustomerId}/timeline`)]);
      const a = account.account || {};
      const h = account.hierarchy;
      const summary = el('div', { class: 'toolbar' },
        el('span', {}, `거래처 코드: ${fmt(a.customerCode)}`),
        el('span', {}, `국가: ${fmt(a.countryCode)}`),
        el('span', {}, `통화: ${fmt(a.currency)}`),
        el('span', {}, `상태: ${fmt(a.status)}`));
      const hierarchy = h ? el('p', { class: 'status-line' }, `계층: ${fmt(h.level)} · 상위 거래처: ${fmt(h.parentErpCustomerId) || '최상위'}`)
        : el('p', { class: 'status-line' }, 'CRM 계층 정보가 없습니다');
      const addHierarchy = !h && window.AX_USER?.roles?.includes('crm:admin')
        ? button('계층 등록', () => ask('거래처 계층 등록', [
          { name: 'parentErpCustomerId', label: '상위 거래처 ID (UUID)' },
          { name: 'level', label: '계층', options: ['GROUP', 'HQ', 'SUBSIDIARY', 'DIVISION', 'PLANT'] },
          { name: 'countryCode', label: '국가 코드', value: a.countryCode || '' },
          { name: 'salesOrgCode', label: '영업 조직 코드' }, { name: 'businessUnitCode', label: '사업부 코드' },
        ], async (v) => api('/accounts/hierarchy', {
          method: 'POST',
          body: { erpCustomerId: r.erpCustomerId, ...v },
        })))
        : null;
      const editHierarchy = h && window.AX_USER?.roles?.includes('crm:admin')
        ? button('계층 수정', () => ask('거래처 계층 수정', [
          { name: 'parentErpCustomerId', label: '상위 거래처 ID (UUID)', value: h.parentErpCustomerId || '' },
          { name: 'level', label: '계층', options: ['GROUP', 'HQ', 'SUBSIDIARY', 'DIVISION', 'PLANT'], value: h.level },
          { name: 'countryCode', label: '국가 코드', value: h.countryCode || '' },
          { name: 'salesOrgCode', label: '영업 조직 코드', value: h.salesOrgCode || '' },
          { name: 'businessUnitCode', label: '사업부 코드', value: h.businessUnitCode || '' },
        ], (v) => api(`/accounts/hierarchy/${h.id}`, { method: 'PATCH', version: h.version, body: v })))
        : null;
      timeline.replaceChildren(card(`Account 360 · ${fmt(a.customerName) || r.fullName}`, el('div', {}, summary, hierarchy,
        items.length
          ? el('ul', { class: 'timeline' }, ...items.map((t) => el('li', {}, `${fmt(t.occurredAt)} [${t.sourceSystem}] ${t.summary}`)))
          : el('p', { class: 'status-line' }, '타임라인 기록이 없습니다')), ...[addHierarchy, editHierarchy].filter(Boolean)));
    };
    const list = card('고객 담당자', table(contacts, [['fullName', '이름'], ['email', '이메일'], ['phone', '전화'], ['preferredChannel', '선호 채널'], ['consentStatus', '수신 동의']], (r) => [
      ...(r.erpCustomerId ? [['Account 360', showAccount]] : []),
      ['활동 기록', () => ask('고객 활동 기록', [
        { name: 'channel', label: '채널', options: ['MEETING', 'PHONE', 'EMAIL', 'NOTE'] }, { name: 'subject', label: '제목', required: true },
        { name: 'content', label: '내용', multiline: true },
      ], (v) => api('/interactions', { method: 'POST', body: { ...v, contactId: r.id, erpCustomerId: r.erpCustomerId || undefined, occurredAt: now() } }))],
    ]), button('+ 담당자 등록', () => ask('담당자 등록', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)' }, { name: 'fullName', label: '이름', required: true },
      { name: 'email', label: '이메일', type: 'email' }, { name: 'phone', label: '전화' },
      { name: 'preferredChannel', label: '선호 채널', options: ['EMAIL', 'PHONE', 'NONE'] }, { name: 'consentStatus', label: '수신 동의', options: ['UNKNOWN', 'GRANTED', 'WITHDRAWN'] }, { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => api('/contacts', { method: 'POST', body: v }))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, list, timeline);
  } },

  requests: { menu: '서비스 요청', async draw() {
    const { items } = await api('/service-requests?size=100');
    return card('서비스 요청·SLA', table(items, [['title', '제목'], ['priority', '우선순위'], ['status', '상태'], ['assigneeId', '담당'], ['responseDueAt', '응답 기한'], ['resolutionDueAt', '해결 기한']], (r) => [
      ['배정', () => ask('서비스 요청 배정', [{ name: 'queue', label: '큐', required: true }, { name: 'assigneeId', label: '담당자 ID', required: true }],
        (v) => api(`/service-requests/${r.id}/assign`, { method: 'POST', version: r.version, body: v }))],
      ['상태 변경', () => ask('상태 변경', [{ name: 'status', label: '상태', options: ['IN_PROGRESS', 'WAITING_CUSTOMER'] }, { name: 'reason', label: '사유' }],
        (v) => api(`/service-requests/${r.id}/status`, { method: 'POST', version: r.version, body: v }))],
      ['해결', () => ask('해결 처리', [{ name: 'resolutionCode', label: '해결 코드', required: true }, { name: 'resolutionNote', label: '해결 내용', multiline: true, required: true }],
        (v) => api(`/service-requests/${r.id}/resolve`, { method: 'POST', version: r.version, body: v }))],
      ['종결', async () => { await api(`/service-requests/${r.id}/close`, { method: 'POST', version: r.version }); await render(current); say('종결 완료'); }],
    ]), button('+ 서비스 요청 접수', () => ask('서비스 요청 접수', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'title', label: '제목', required: true },
      { name: 'description', label: '내용', multiline: true, required: true }, { name: 'priority', label: '우선순위', options: PRIORITY },
    ], (v) => api('/service-requests', { method: 'POST', body: v }))));
  } },

  claims: { menu: '고객 클레임', async draw() {
    const { items } = await api('/customer-claims?size=100');
    return card('고객 클레임·QMS 이관', table(items, [['title', '제목'], ['severity', '심각도'], ['status', '상태'], ['qmsCaseId', 'QMS 사례'], ['customerCommunicationStatus', '고객 회신']], (r) => [
      ['QMS 이관', async () => { await api(`/customer-claims/${r.id}/refer-to-qms`, { method: 'POST', version: r.version }); await render(current); say('QMS 이관 요청 완료'); }],
      ['종결', () => ask('클레임 종결', [{ name: 'customerResponse', label: '고객 회신 내용', multiline: true, required: true }],
        (v) => api(`/customer-claims/${r.id}/close`, { method: 'POST', version: r.version, body: v }))],
    ]), button('+ 클레임 접수', () => ask('고객 클레임 접수', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'productId', label: '제품 ID (UUID)' },
      { name: 'title', label: '제목', required: true }, { name: 'description', label: '내용', multiline: true, required: true },
      { name: 'severity', label: '심각도', options: PRIORITY },
    ], (v) => api('/customer-claims', { method: 'POST', body: v }))));
  } },

  analytics: { menu: '영업 분석', async draw() {
    // 기회는 /dashboards/pipeline 집계를 쓰고, 서비스 요청·클레임·인사이트는 페이지 응답({ items })이다(최대 100건 기준 집계).
    const [pipeline, requestsPage, claimsPage, insightsPage] = await Promise.all([api('/dashboards/pipeline'), api('/service-requests?size=100'), api('/customer-claims?size=100'), api('/insights?size=100')]);
    const requests = requestsPage.items;
    const claims = claimsPage.items;
    const insights = insightsPage.items;
    const open = pipeline.items.filter((o) => o.status === 'OPEN');
    const openCount = open.reduce((sum, row) => sum + Number(row.opportunityCount || 0), 0);
    const wonCount = pipeline.items.filter((o) => o.stage === 'WON').reduce((sum, row) => sum + Number(row.opportunityCount || 0), 0);
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const kpis = el('div', { class: 'ep-kpi-grid' },
      kpi('진행 중 기회', openCount, `전체 ${pipeline.total.opportunityCount}건`),
      kpi('수주(WON)', wonCount, 'CRM 전체 원장 기준'),
      kpi('미해결 서비스 요청', requests.filter((r) => !['RESOLVED', 'CLOSED'].includes(r.status)).length, 'SLA 관리 대상'),
      kpi('진행 중 클레임', claims.filter((c) => c.status !== 'CLOSED').length, 'QMS 연계 포함'));
    const pipelineSummary = card('파이프라인 단계별 요약', table(pipeline.items, [
      ['stage', '단계'], ['status', '상태'], ['opportunityCount', '기회 수'], ['expectedAmount', '예상 금액'], ['weightedAmount', '가중 금액'],
    ], () => []));
    const proposals = card('AI 제안 검토 (사람 승인 필수)', table(insights, [['insightType', '유형'], ['content', '제안'], ['confidence', '신뢰도'], ['status', '상태']], (r) => r.status !== 'PROPOSED' ? [] : [
      ['수용', async () => { await api(`/insights/${r.id}/accept`, { method: 'POST', version: r.version }); await render(current); say('제안 수용 완료'); }],
      ['거절', () => ask('제안 거절', [{ name: 'reason', label: '거절 사유', required: true }], (v) => api(`/insights/${r.id}/reject`, { method: 'POST', version: r.version, body: v }))],
    ]));
    // PRM 지표(매니저·관리자): 데이터 범위 안 전체 기간 합계, 분모 0이면 '-'
    const m = isManager() ? await api('/partner/metrics').catch(() => null) : null;
    const pct = (v) => (v === null || v === undefined ? '-' : `${v}%`);
    const total = (rows) => rows.reduce((n, r) => n + r.count, 0);
    const prm = m && el('div', { class: 'ep-kpi-grid' },
      kpi('Deal 승인율', pct(m.dealRegistrations.approvalRate), `등록 ${total(m.dealRegistrations.byStatus)}건`),
      kpi('Deal 전환율', pct(m.dealRegistrations.conversionRate), '승인 건 중 Opportunity 전환'),
      kpi('Lead 배정 수락률', pct(m.leadAssignments.acceptanceRate), `배정 ${total(m.leadAssignments.byStatus)}건`),
      kpi('견적 승인율', pct(m.quotes.approvalRate), `견적 ${total(m.quotes.byStatus)}건`));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpis, pipelineSummary, ...(prm ? [card('PRM 지표', prm)] : []), proposals);
  } },
};

views.rates = { menu: '환율', async draw() {
  const page = await api('/exchange-rates');
  // 등록·수정은 crm:admin만 가능하며, 이미 저장된 Opportunity·견적의 고정 환율은 바뀌지 않는다.
  const register = (r = {}) => ask('환율 등록·수정', [
    { name: 'currency', label: '통화 (예: USD)', value: r.currency, required: true },
    { name: 'rateDate', label: '환율일', type: 'date', value: r.rateDate || new Date().toISOString().slice(0, 10), required: true },
    { name: 'rateToKrw', label: '1 통화당 KRW', value: r.rateToKrw, required: true },
  ], ({ currency, rateDate, rateToKrw }) => api(`/exchange-rates/${encodeURIComponent(currency.toUpperCase())}/${encodeURIComponent(rateDate)}`, { method: 'PUT', body: { rateToKrw } }));
  return card('환율 (KRW 기준·일자별)', table(page.items, [['currency', '통화'], ['rateDate', '환율일'], ['rateToKrw', '1 통화당 KRW'], ['updatedBy', '수정자'], ['updatedAt', '수정']],
    (r) => (isAdmin() ? [['수정', () => register(r)]] : [])), ...(isAdmin() ? [button('+ 환율 등록', () => register())] : []));
} };

// ---------- 파트너(PRM): Deal Registration·Lead 배정·견적 ----------
// 선점 충돌로 승인이 막히면(409) 반려·충돌 처리만 가능함을 안내한다.
const overlapHint = (request) => request.catch((err) => {
  throw /overlaps an active partner protection/.test(err.message) ? new Error('다른 파트너의 보호 중 건과 겹쳐 승인할 수 없습니다. 반려 또는 충돌로 처리하세요') : err;
});

// 견적 품목은 한 줄에 '품목ID, 수량, 단가' 하나씩 입력한다(쉼표·공백 구분, 1~50줄은 서버가 검증).
// ponytail: 품목 ID 직접 입력. 품목 검색·단가 자동 채움은 ERP 품목·단가 API 연동 시 확장.
const parseLines = (text) => text.split('\n').map((l) => l.trim()).filter(Boolean).map((l, i) => {
  const [itemId, quantity, unitPrice, extra] = l.split(/[\s,]+/);
  if (!unitPrice || extra) throw new Error(`품목 ${i + 1}번째 줄: '품목ID, 수량, 단가' 형식으로 입력하세요 (단가에 천 단위 쉼표 제외)`);
  return { itemId, quantity, unitPrice };
});
const quoteFields = (q = {}) => [
  { name: 'currency', label: '통화', value: q.currency || 'KRW', required: true },
  { name: 'lines', label: "품목 (한 줄에 '품목ID, 수량, 단가')", multiline: true, required: true, value: (q.lines || []).map((l) => `${l.itemId}, ${l.quantity}, ${l.unitPrice}`).join('\n') },
  { name: 'notes', label: '메모', multiline: true, value: q.notes || '' },
];
const quoteBody = ({ lines, ...v }) => ({ ...v, lines: parseLines(lines) });
// 서버 update_quote와 같은 수정 가능 조건: 초안·반려, 또는 승인 후 ERP 주문 반려.
const quoteEditable = (q) => ['DRAFT', 'REJECTED'].includes(q.status) || (q.status === 'APPROVED' && q.orderStatus === 'REJECTED');

let quoteDealId = null; // 대화상자 처리 후 화면을 다시 그려도 열려 있던 견적 패널을 유지한다.
views.partner = { menu: '파트너', async draw() {
  const [deals, assignments, managed, pending, handoffs, handoffSummary] = await Promise.all([api('/partner/deal-registrations?size=100'), api('/partner/lead-assignments'),
    isManager() ? api('/partner/lead-assignments/managed') : null, isManager() ? api('/partner/quotes?status=SUBMITTED') : null,
    isManager() ? api('/partner/handoffs?size=100') : null, isManager() ? api('/partner/handoffs/summary') : null]);
  const quotes = el('div', {});
  const showQuotes = async (deal) => {
    quoteDealId = deal.id;
    const page = await api(`/partner/opportunities/${deal.opportunityId}/quotes`);
    const rows = page.items.map((q) => ({ ...q, lineCount: q.lines.length }));
    const history = el('div', {});
    const showHistory = async (q) => {
      const page = await api(`/partner/quotes/${q.id}/history`);
      history.replaceChildren(el('ul', { class: 'timeline' }, ...page.items.map((h) => el('li', {}, `${fmt(h.createdAt)} ${h.action} · ${h.actorId}${h.reason ? ` · ${h.reason}` : ''}`))));
    };
    quotes.replaceChildren(card(`견적 · ${deal.prospectName}`, el('div', {}, table(rows, [['status', '상태'], ['currency', '통화'], ['lineCount', '품목 수'], ['fxRate', '환율'], ['totalAmountKrw', 'KRW 환산'], ['orderStatus', 'ERP 주문'], ['updatedAt', '수정']], (q) => [
      ['이력', () => showHistory(q)],
      ...(quoteEditable(q) ? [['수정', () => ask('견적 수정', quoteFields(q), (v) => fxHint(api(`/partner/quotes/${q.id}`, { method: 'PATCH', version: q.version, body: quoteBody(v) })))]] : []),
      ...(q.status === 'DRAFT' ? [['제출', async () => { await api(`/partner/quotes/${q.id}/submit`, { method: 'POST', version: q.version }); await render(current); say('견적 제출 완료'); }]] : []),
      ...(q.status === 'SUBMITTED' && isManager() ? [
        ['승인', () => ask('견적 승인', [{ name: 'reason', label: '메모' }], (v) => api(`/partner/quotes/${q.id}/review`, { method: 'POST', version: q.version, body: { decision: 'APPROVE', ...v } }))],
        ['반려', () => ask('견적 반려', [{ name: 'reason', label: '사유', required: true }], (v) => api(`/partner/quotes/${q.id}/review`, { method: 'POST', version: q.version, body: { decision: 'REJECT', ...v } }))],
      ] : []),
      ...(q.status === 'APPROVED' && q.orderStatus === 'NOT_REQUESTED' ? [['ERP 주문 인계', () => ask('ERP 주문 인계 요청', [{ name: 'note', label: '메모' }], (v) => api(`/partner/quotes/${q.id}/handoff`, { method: 'POST', version: q.version, body: v }).catch((err) => { throw /must be WON/.test(err.message) ? new Error('Opportunity가 수주(WON) 단계여야 ERP 주문 인계를 요청할 수 있습니다') : err; }))]] : []),
    ]), history),
    button('+ 견적 작성', () => ask('견적 작성', quoteFields(), (v) => fxHint(api(`/partner/opportunities/${deal.opportunityId}/quotes`, { method: 'POST', body: quoteBody(v) }))))));
  };
  const dealColumns = [['prospectName', '잠재 고객'], ['salesOrgCode', '영업 조직'], ['expectedAmount', '예상 금액'], ['currency', '통화'], ['status', '상태'], ['protectionUntil', '보호 기한'], ['opportunityStage', 'Opportunity 단계'], ['submittedBy', '등록자'],
    ...(isManager() ? [['duplicateCandidateCount', '중복 후보'], ['protectedConflictCount', '선점 충돌']] : [])];
  const dealList = card('Deal Registration', table(deals.items, dealColumns, (r) => [
    ...(isManager() && ['SUBMITTED', 'UNDER_REVIEW'].includes(r.status) ? [['심사', () => ask('Deal 심사', [
      { name: 'decision', label: '판정', options: r.protectedConflictCount > 0 ? ['REJECT', 'CONFLICT'] : ['APPROVE', 'REJECT', 'CONFLICT'] },
      { name: 'protectionUntil', label: '보호 기한 (승인 시 필수)', type: 'date' }, { name: 'reason', label: '사유 (반려·충돌 시 필수)' },
    ], (v) => overlapHint(api(`/partner/deal-registrations/${r.id}/review`, { method: 'POST', version: r.version, body: v })))]] : []),
    ...(r.status === 'APPROVED' ? [['Opportunity 전환', async () => { await fxHint(api(`/partner/deal-registrations/${r.id}/convert`, { method: 'POST', version: r.version })); await render(current); say('Opportunity 전환 완료'); }]] : []),
    ...(r.status === 'CONVERTED' && r.opportunityId ? [['견적', () => showQuotes(r)]] : []),
  ]), button('+ Deal 등록', () => ask('Deal Registration 등록', [
    { name: 'prospectName', label: '잠재 고객명', required: true }, { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)' }, { name: 'productId', label: '제품 ID (UUID)' },
    { name: 'salesOrgCode', label: '영업 조직 코드' }, { name: 'businessUnitCode', label: '사업부 코드' },
    { name: 'expectedAmount', label: '예상 금액' }, { name: 'currency', label: '통화', value: 'KRW' }, { name: 'expectedCloseDate', label: '예상 종결일', type: 'date' },
  ], (v) => api('/partner/deal-registrations', { method: 'POST', body: v }))));
  const assignmentList = card('내 Lead 배정', table(assignments, [['prospectName', '잠재 고객'], ['status', '상태'], ['acceptBy', '수락 기한'], ['acceptedAt', '수락 시각'], ['assignedBy', '배정자']], (r) => r.status !== 'ASSIGNED' ? [] : [
    ['수락', async () => { await api(`/partner/leads/${r.leadId}/assignments/${r.id}/accept`, { method: 'POST' }); await render(current); say('Lead 배정 수락 완료'); }],
    ['거절', () => ask('Lead 배정 거절', [{ name: 'reason', label: '거절 사유', required: true }], (v) => api(`/partner/leads/${r.leadId}/assignments/${r.id}/decline`, { method: 'POST', body: v }))],
  ]));
  const opened = deals.items.find((d) => d.id === quoteDealId && d.opportunityId);
  if (opened) await showQuotes(opened);
  // 매니저 배정 현황: Lead별 최신 배정이 만료·거절이면 바로 재배정할 수 있다.
  const latest = new Set();
  const managedList = managed && card('배정 현황 (매니저)', table(managed, [['prospectName', '잠재 고객'], ['assignedTo', '파트너'], ['status', '상태'], ['acceptBy', '수락 기한'], ['acceptedAt', '수락 시각'], ['declineReason', '거절 사유'], ['leadOwnerId', 'Lead 담당']], (r) => {
    const first = !latest.has(r.leadId);
    latest.add(r.leadId);
    return first && ['EXPIRED', 'DECLINED'].includes(r.status) ? [['재배정', () => ask('파트너 Lead 재배정', [
      { name: 'assigneeId', label: '파트너 사용자 ID', required: true },
      { name: 'acceptBy', label: '수락 기한', type: 'datetime-local', required: true },
    ], (v) => api(`/partner/leads/${r.leadId}/assign`, { method: 'POST', version: r.leadVersion, body: { ...v, acceptBy: new Date(v.acceptBy).toISOString() } }))]] : [];
  }));
  // 매니저 견적 승인 대기: Deal별 견적 패널을 열지 않고 바로 승인·반려한다.
  const pendingList = pending && card('견적 승인 대기 (매니저)', table(pending.items.map((q) => ({ ...q, lineCount: q.lines.length })),
    [['opportunityName', 'Opportunity'], ['createdBy', '작성자'], ['currency', '통화'], ['lineCount', '품목 수'], ['totalAmountKrw', 'KRW 환산'], ['updatedAt', '제출']], (q) => [
      ['승인', () => ask('견적 승인', [{ name: 'reason', label: '메모' }], (v) => api(`/partner/quotes/${q.id}/review`, { method: 'POST', version: q.version, body: { decision: 'APPROVE', ...v } }))],
      ['반려', () => ask('견적 반려', [{ name: 'reason', label: '사유', required: true }], (v) => api(`/partner/quotes/${q.id}/review`, { method: 'POST', version: q.version, body: { decision: 'REJECT', ...v } }))],
    ]));
  const handoffMetrics = handoffSummary && card('ERP Handoff 요약', el('div', { class: 'toolbar' },
    el('span', {}, `전체 ${handoffSummary.total}건`), el('span', {}, `대기 ${handoffSummary.pendingCount}건`),
    el('span', {}, `수락 ${handoffSummary.acceptedCount}건`), el('span', {}, `거절 ${handoffSummary.rejectedCount}건`),
    el('span', {}, `불일치 ${handoffSummary.inconsistentCount}건`)));
  const handoffList = handoffs && card('ERP Handoff 운영', table(handoffs.items, [
    ['status', '상태'], ['orderStatus', 'ERP 주문'], ['rejectionCode', '거절 코드'], ['rejectionReason', '거절 사유'], ['attemptCount', '시도'], ['requestedAt', '요청 시각'], ['completedAt', '완료 시각'],
  ], () => []));
  return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, dealList, ...(pendingList ? [pendingList] : []), assignmentList, ...(managedList ? [managedList] : []), ...(handoffMetrics ? [handoffMetrics] : []), ...(handoffList ? [handoffList] : []), quotes);
} };

// ---------- 알림 (STD-UI-09 훅) ----------
async function refreshNotifications() {
  // 목록별로 따로 불러와 권한 없는 목록(403)이 있어도 나머지 알림은 보여준다.
  const load = (allowed, path) => (allowed ? api(path) : Promise.reject(new Error('skip')));
  const prmUser = hasRole('crm:partner-sales', 'crm:sales-representative', 'crm:sales-manager', 'crm:admin');
  const [requests, claims, assignments, deals, pendingQuotes, decidedQuotes] = (await Promise.allSettled([
    api('/service-requests?size=100').then((r) => r.items), api('/customer-claims?status=RESPONSE_READY&size=100').then((r) => r.items),
    load(prmUser, '/partner/lead-assignments'), load(isManager(), '/partner/deal-registrations?size=100'),
    load(isManager(), '/partner/quotes?status=SUBMITTED'), load(prmUser && !isManager(), '/partner/quotes'),
  ])).map((r) => (r.status === 'fulfilled' ? r.value : null));
  const weekAgo = Date.now() - 7 * 24 * 3600 * 1000;
  const soon = Date.now() + 24 * 3600 * 1000;
  const overdue = (requests || []).filter((r) => !['RESOLVED', 'CLOSED'].includes(r.status) && new Date(r.resolutionDueAt) < new Date());
  window.AX_NOTIFICATIONS = [
    ...overdue.map((r) => ({ id: `sr-${r.id}`, kind: 'alarm', tag: 'SLA', title: `SLA 초과: ${r.title}`, desc: `해결 기한 ${fmt(r.resolutionDueAt)}`, time: fmt(r.resolutionDueAt), url: './crm.html#requests' })),
    ...(claims || []).map((c) => ({ id: `cl-${c.id}`, kind: 'alarm', tag: '클레임', title: `고객 회신 준비: ${c.title}`, desc: 'QMS 조사 결과가 도착했습니다', time: fmt(c.updatedAt), url: './crm.html#claims' })),
    ...(assignments || []).filter((a) => a.status === 'ASSIGNED' && new Date(a.acceptBy) <= soon).map((a) => ({ id: `la-${a.id}`, kind: 'alarm', tag: 'Lead 배정', title: `수락 기한 임박: ${a.prospectName}`, desc: `수락 기한 ${fmt(a.acceptBy)}`, time: fmt(a.acceptBy), url: './crm.html#partner' })),
    ...(deals?.items || []).filter((d) => ['SUBMITTED', 'UNDER_REVIEW'].includes(d.status)).map((d) => ({ id: `dr-${d.id}`, kind: 'alarm', tag: 'Deal 심사', title: `심사 대기: ${d.prospectName}`, desc: `등록자 ${d.submittedBy}`, time: fmt(d.createdAt), url: './crm.html#partner' })),
    ...(pendingQuotes?.items || []).map((q) => ({ id: `qs-${q.id}`, kind: 'alarm', tag: '견적 승인', title: `승인 대기 견적: ${q.opportunityName}`, desc: `작성자 ${q.createdBy} · KRW ${fmt(q.totalAmountKrw)}`, time: fmt(q.updatedAt), url: './crm.html#partner' })),
    // 파트너: 최근 7일 안에 승인·반려된 본인 견적(읽음 처리 없음, 기간이 지나면 사라짐)
    ...(decidedQuotes?.items || []).filter((q) => ['APPROVED', 'REJECTED'].includes(q.status) && new Date(q.updatedAt) >= weekAgo).map((q) => ({ id: `qd-${q.id}`, kind: 'alarm', tag: '견적 결과', title: `견적 ${q.status === 'APPROVED' ? '승인' : '반려'}: ${q.opportunityName}`, desc: `KRW ${fmt(q.totalAmountKrw)}`, time: fmt(q.updatedAt), url: './crm.html#partner' })),
  ];
  window.AXCommon?.refreshNotifications?.();
}

// ---------- 탭 전환 ----------
let current = 'leads';
async function render(tab) {
  const pane = $(`#tab-${tab}`);
  try { pane.replaceChildren(await views[tab].draw()); } catch (err) { pane.replaceChildren(); say(err.message, true); }
}

async function show(tab, push = true) {
  if (!Object.hasOwn(views, tab)) tab = 'leads';
  current = tab;
  document.querySelectorAll('[data-tab]').forEach((b) => {
    const on = b.dataset.tab === tab;
    b.classList.toggle('active', on);
    if (on && b.closest('.ep-nav')) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current');
  });
  document.querySelectorAll('.tab-pane').forEach((p) => p.classList.toggle('active', p.id === `tab-${tab}`));
  $('header').setAttribute('data-ax-current-menu', views[tab].menu);
  if (push) history.pushState({ tab }, '', `#${tab}`);
  say('');
  await render(tab);
}

document.querySelectorAll('[data-tab]').forEach((b) => b.addEventListener('click', () => show(b.dataset.tab)));
window.addEventListener('popstate', () => show(location.hash.slice(1), false));
$('#login').addEventListener('click', () => login().catch((e) => { $('#gate-error').textContent = e.message; }));

try {
  const user = await start();
  if (user) {
    $('#app').hidden = false;
    await show(location.hash.slice(1) || (isPartnerOnly() ? 'partner' : 'leads'), false);
    refreshNotifications();
    setInterval(refreshNotifications, 60_000);
  } else {
    $('#gate').hidden = false;
  }
} catch (err) {
  $('#gate').hidden = false;
  $('#gate-error').textContent = err.message;
}
