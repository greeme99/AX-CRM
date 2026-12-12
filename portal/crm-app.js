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

const fmt = (v) => (v === null || v === undefined ? '' : String(v).length > 19 && /T\d\d:/.test(v) ? String(v).slice(0, 16).replace('T', ' ') : String(v));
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

  contacts: { menu: '고객 정보', async draw() {
    const contacts = await api('/contacts?size=100');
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
    const items = await api('/service-requests');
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
    const items = await api('/customer-claims');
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
    const [opps, requests, claims, insights] = await Promise.all([api('/opportunities?size=100'), api('/service-requests'), api('/customer-claims'), api('/insights')]);
    const open = opps.items.filter((o) => o.status === 'OPEN');
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const kpis = el('div', { class: 'ep-kpi-grid' },
      kpi('진행 중 기회', open.length, `전체 ${opps.total}건`),
      kpi('수주(WON)', opps.items.filter((o) => o.stage === 'WON').length, '최근 100건 기준'),
      kpi('미해결 서비스 요청', requests.filter((r) => !['RESOLVED', 'CLOSED'].includes(r.status)).length, 'SLA 관리 대상'),
      kpi('진행 중 클레임', claims.filter((c) => c.status !== 'CLOSED').length, 'QMS 연계 포함'));
    const proposals = card('AI 제안 검토 (사람 승인 필수)', table(insights, [['insightType', '유형'], ['content', '제안'], ['confidence', '신뢰도'], ['status', '상태']], (r) => r.status !== 'PROPOSED' ? [] : [
      ['수용', async () => { await api(`/insights/${r.id}/accept`, { method: 'POST', version: r.version }); await render(current); say('제안 수용 완료'); }],
      ['거절', () => ask('제안 거절', [{ name: 'reason', label: '거절 사유', required: true }], (v) => api(`/insights/${r.id}/reject`, { method: 'POST', version: r.version, body: v }))],
    ]));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpis, proposals);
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

// ---------- 알림 (STD-UI-09 훅) ----------
async function refreshNotifications() {
  try {
    const [requests, claims] = await Promise.all([api('/service-requests'), api('/customer-claims?status=RESPONSE_READY')]);
    const overdue = requests.filter((r) => !['RESOLVED', 'CLOSED'].includes(r.status) && new Date(r.resolutionDueAt) < new Date());
    window.AX_NOTIFICATIONS = [
      ...overdue.map((r) => ({ id: `sr-${r.id}`, kind: 'alarm', tag: 'SLA', title: `SLA 초과: ${r.title}`, desc: `해결 기한 ${fmt(r.resolutionDueAt)}`, time: fmt(r.resolutionDueAt), url: './crm.html#requests' })),
      ...claims.map((c) => ({ id: `cl-${c.id}`, kind: 'alarm', tag: '클레임', title: `고객 회신 준비: ${c.title}`, desc: 'QMS 조사 결과가 도착했습니다', time: fmt(c.updatedAt), url: './crm.html#claims' })),
    ];
    window.AXCommon?.refreshNotifications?.();
  } catch { /* 권한이 없는 메뉴의 알림은 건너뛴다 */ }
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
    await show(location.hash.slice(1) || 'leads', false);
    refreshNotifications();
    setInterval(refreshNotifications, 60_000);
  } else {
    $('#gate').hidden = false;
  }
} catch (err) {
  $('#gate').hidden = false;
  $('#gate-error').textContent = err.message;
}
