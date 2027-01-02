// AX-CRM 포털 업무 화면 로직: 6개 메뉴의 목록·등록·상태 전이를 CRM API로 처리한다.
import { api, login, start } from './crm-sso.js';
import { applyStaticI18n, getLang, setLang, t } from './i18n.js';
import { drawCombinedDashboard } from './dashboards.js';

const $ = (sel) => document.querySelector(sel);
const statusEl = $('#status');
const say = (msg, err = false) => { statusEl.textContent = msg; statusEl.classList.toggle('err', err); };

// 서버 데이터는 항상 textContent로만 넣어 스크립트 삽입을 막는다.
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    // 실패한 동작이 조용히 사라지지 않게 사유를 상태줄에 보여준다.
    if (k === 'onclick') node.addEventListener('click', (ev) => new Promise((done) => done(v(ev))).catch((err) => say(err.message, true)));
    else node.setAttribute(k, v);
  }
  for (const c of children) node.append(c instanceof Node ? c : document.createTextNode(c ?? ''));
  return node;
}

// 서버 시각(UTC ISO)은 브라우저 현지 시각 'YYYY-MM-DD HH:mm'으로 보여준다(sv-SE 로캘이 ISO 형식과 같은 순서).
const localTime = (v) => { const d = new Date(v); return Number.isNaN(d.getTime()) ? String(v) : d.toLocaleString('sv-SE', { hour12: false }).slice(0, 16); };
const fmt = (v) => (v === null || v === undefined ? '' : /^-?\d+\.\d+$/.test(v) ? Number(v).toLocaleString('ko-KR', { maximumFractionDigits: 2 }) : String(v).length > 19 && /T\d\d:/.test(v) ? localTime(v) : String(v));
const pill = (s) => el('span', { class: `pill ${/WON|CONVERTED|RESOLVED|CLOSED|ACCEPTED|QUALIFIED/.test(s) ? 'ok' : /LOST|DISQUALIFIED|REJECTED/.test(s) ? 'err' : 'info'}` }, s);

// ---------- 기준정보(고객·품목) 이름 ----------
const masters = { account: new Map(), item: new Map(), product: new Map() };
const MASTER_OF = { erpCustomerId: 'account', parentErpCustomerId: 'account', itemId: 'item', productId: 'product' };
async function loadMasters() {
  const [accounts, items] = await Promise.all([
    api('/accounts?size=100').catch(() => ({ items: [] })),
    api('/items?size=100').catch(() => ({ items: [] })),
  ]);
  masters.account = new Map(accounts.items.map((a) => [a.erpCustomerId, `${a.customerCode || ''} ${a.customerName || ''}`.trim()]));
  // 전망·공급계약의 itemId 는 CRM 품목 projection 키(id), 제품 ID 는 MDM 품목 ID(itemId)다.
  masters.item = new Map(items.items.map((i) => [i.id, `${i.itemCode} ${i.itemName}`]));
  masters.product = new Map(items.items.map((i) => [i.itemId, `${i.itemCode} ${i.itemName}`]));
}
const nameOf = (key, value) => masters[MASTER_OF[key]]?.get(value);
const pickOptions = (f) => {
  const map = masters[MASTER_OF[f.name]];
  if (!map?.size) return null;
  const rows = [...map];
  if (f.value && !map.has(f.value)) rows.unshift([f.value, f.value]);
  return [['', f.required ? '선택하세요' : '(없음)'], ...rows];
};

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
    const picks = pickOptions(f);
    const label = picks ? f.label.replace(/ ID \(UUID(, 선택)?\)| ID \(UUID\)/, '') : f.label;
    box.append(el('label', { for: id }, `${label}${f.required ? ' *' : ''}`));
    const options = picks || f.options?.map((o) => [o, o]);
    const input = options
      ? el('select', { id, name: f.name, class: 'input-text' }, ...options.map(([value, text]) => el('option', { value }, text)))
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
let oppViewMode = 'table'; // 'table' | 'kanban'
let oppPipelineFilter = '';
let pipelineDefs = null;
const loadPipelines = async () => {
  if (!pipelineDefs) pipelineDefs = (await api('/pipelines').catch(() => ({ items: [] }))).items || [];
  return pipelineDefs;
};
const stageLabel = (defs, pipelineCode, stageCode) => {
  const p = defs.find((x) => x.code === pipelineCode) || defs[0];
  const st = p?.stages?.find((x) => x.code === stageCode);
  return st ? (getLang() === 'en' ? st.labelEn : st.labelKo) : stageCode;
};
const barCell = (actual, forecast, cls = '') => {
  const f = Number(forecast || 0);
  const a = Number(actual || 0);
  const pct = f > 0 ? Math.min(100, Math.round((a / f) * 100)) : 0;
  return el('span', {}, el('span', { class: 'mini-bar' }, el('span', { class: `mini-bar-fill ${cls}`, style: `width:${pct}%` })), `${a} (${f > 0 ? `${Math.round((a / f) * 100)}%` : '-'})`);
};

function table(rows, columns, actions) {
  if (!rows.length) return el('p', { class: 'status-line' }, '등록된 데이터가 없습니다');
  const head = el('tr', {}, ...columns.map(([, label]) => el('th', {}, label)), el('th', {}, '작업'));
  const body = rows.map((r) => el('tr', {},
    ...columns.map(([key]) => el('td', {}, key === 'status' || key === 'stage' ? pill(r[key]) : nameOf(key, r[key]) ?? fmt(r[key]))),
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
  dashboard: { menu: '대시보드', draw: () => drawCombinedDashboard(api, { el, card, pill, fmt }, isPartnerOnly() ? 'prm' : 'crm', { showKpiReport: !isPartnerOnly() }) },
  leads: { menu: 'Lead', async draw() {
    const [page, rulesPage] = await Promise.all([
      api('/leads?size=100'),
      isManager() ? api('/lead-routing-rules?size=100').catch(() => null) : null,
    ]);
    const leadCard = card('Lead 관리', table(page.items, [['prospectName', '잠재 고객'], ['contactName', '담당자'], ['source', '유입 경로'], ['qualificationGrade', 'BANT 등급'], ['ownerId', '담당자 ID'], ['status', '상태'], ['updatedAt', '수정']], (r) => [
      ['BANT 평가', () => ask('Lead BANT+Partner 평가', [
        { name: 'need', label: '구매 니즈 있음 (true/false)', options: ['true', 'false'], value: String(r.bantNeed ?? true) },
        { name: 'budget', label: '예산 확보 (true/false)', options: ['true', 'false'], value: String(r.bantBudget ?? false) },
        { name: 'timing', label: '구매 시기', options: ['WITHIN_6M', 'OVER_6M'], value: r.bantTiming || 'WITHIN_6M' },
        { name: 'partnerContactIntention', label: '파트너 접촉 의사 (true/false)', options: ['true', 'false'], value: String(r.partnerContactIntention ?? true) },
      ], (v) => api(`/leads/${r.id}/bant`, {
        method: 'POST',
        body: {
          need: v.need === 'true',
          budget: v.budget === 'true',
          timing: v.timing,
          partnerContactIntention: v.partnerContactIntention === 'true',
        },
      }))],
      ...(r.status === 'NEW' ? [['검토 시작', () => ask('Lead 검토 시작', [{ name: 'reason', label: '메모' }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'START', ...v } }))]] : []),
      ...(r.status === 'QUALIFYING' ? [['적격', () => ask('Lead 적격 판정', [{ name: 'reason', label: '사유' }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'QUALIFY', ...v } }))]] : []),
      ...(['NEW', 'QUALIFYING'].includes(r.status) ? [['부적격', () => ask('Lead 부적격 판정', [{ name: 'reason', label: '사유', required: true }], (v) => api(`/leads/${r.id}/qualify`, { method: 'POST', version: r.version, body: { decision: 'DISQUALIFY', ...v } }))]] : []),
      ...(r.status === 'QUALIFIED' ? [['전환', () => ask('Opportunity 전환', [
        { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)' }, { name: 'opportunityName', label: '기회명', required: true },
        { name: 'pipelineType', label: '파이프라인', options: ['STANDARD', 'ENTERPRISE_OEM', 'CHANNEL', 'PROCUREMENT'], value: 'STANDARD' },
        { name: 'expectedAmount', label: '예상 금액' }, { name: 'currency', label: '통화', value: 'KRW', required: true }, { name: 'expectedCloseDate', label: '예상 종결일', type: 'date' },
      ], (v) => fxHint(api(`/leads/${r.id}/convert`, { method: 'POST', version: r.version, body: v })))]] : []),
      ...(isManager() && !['CONVERTED', 'DISQUALIFIED'].includes(r.status) ? [
        ['자동 배정', () => ask('규칙 기반 자동 배정', [
          { name: 'countryCode', label: '국가 코드 (선택)' },
          { name: 'productGroup', label: '제품군 (선택)' },
        ], (v) => api(`/leads/${r.id}/auto-route`, { method: 'POST', version: r.version, body: v }))],
        ['파트너 배정', () => ask('파트너 Lead 배정', [
          { name: 'assigneeId', label: '파트너 사용자 ID', required: true },
          { name: 'acceptBy', label: '수락 기한', type: 'datetime-local', required: true },
        ], (v) => api(`/partner/leads/${r.id}/assign`, { method: 'POST', version: r.version, body: { ...v, acceptBy: new Date(v.acceptBy).toISOString() } }))],
      ] : []),
    ]), button('+ Lead 등록', () => ask('Lead 등록', [
      { name: 'prospectName', label: '잠재 고객명', required: true }, { name: 'contactName', label: '담당자명' },
      { name: 'email', label: '이메일', type: 'email' }, { name: 'phone', label: '전화' }, { name: 'source', label: '유입 경로' }, { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => api('/leads', { method: 'POST', body: v }))));
    const rulesCard = rulesPage && card('자동 배정 규칙 (리캐치)', table(rulesPage.items, [
      ['priority', '우선순위'], ['name', '규칙명'], ['source', '유입 경로'], ['countryCode', '국가'], ['productGroup', '제품군'], ['assignMode', '모드'], ['assignOwnerId', '배정 대상'], ['active', '활성'],
    ], (r) => [
      [r.active ? '비활성화' : '활성화', async () => { await api(`/lead-routing-rules/${r.id}`, { method: 'PATCH', version: r.version, body: { active: !r.active } }); await render(current); say('규칙 상태 변경 완료'); }],
    ]), button('+ 규칙 등록', () => ask('자동 배정 규칙 등록', [
      { name: 'name', label: '규칙명', required: true },
      { name: 'priority', label: '우선순위 (낮을수록 우선)', type: 'number', value: '100' },
      { name: 'source', label: '유입 경로 (선택)' },
      { name: 'countryCode', label: '국가 코드 (선택)' },
      { name: 'productGroup', label: '제품군 (선택)' },
      { name: 'salesOrgCode', label: '영업 조직 코드 (선택)' },
      { name: 'assignMode', label: '배정 모드', options: ['INTERNAL', 'PARTNER'], value: 'INTERNAL' },
      { name: 'assignOwnerId', label: '배정 대상 사용자 ID', required: true },
      { name: 'acceptHours', label: '파트너 수락 기한(시간)', type: 'number', value: '48' },
    ], (v) => api('/lead-routing-rules', { method: 'POST', body: v }))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, leadCard, ...(rulesCard ? [rulesCard] : []));
  } },

  opportunities: { menu: 'Opportunity', async draw() {
    const [defs, page, wlRes] = await Promise.all([
      loadPipelines(),
      api(`/opportunities?size=100${oppPipelineFilter ? `&pipelineType=${encodeURIComponent(oppPipelineFilter)}` : ''}`),
      api('/win-loss-codes').catch(() => ({ items: [] })),
    ]);
    const wlOptions = ['', ...(wlRes.items || []).map((c) => c.code)];
    const pipelineSel = el('select', { class: 'input-text', style: 'width:auto;' },
      el('option', { value: '' }, '전체 파이프라인'),
      ...defs.map((p) => el('option', { value: p.code }, getLang() === 'en' ? p.nameEn : p.nameKo)));
    pipelineSel.value = oppPipelineFilter;
    pipelineSel.addEventListener('change', () => { oppPipelineFilter = pipelineSel.value; render(current); });
    const toggleBtn = el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => { oppViewMode = oppViewMode === 'table' ? 'kanban' : 'table'; render(current); } }, oppViewMode === 'table' ? t('칸반 보드') : t('테이블'));
    const nextStages = { OPEN: 'DISCOVERY', DISCOVERY: 'PROPOSAL', PROPOSAL: 'NEGOTIATION', NEGOTIATION: 'WON' };
    const kanban = () => {
      const stages = ['OPEN', 'DISCOVERY', 'PROPOSAL', 'NEGOTIATION', 'WON', 'LOST'];
      return el('div', { class: 'kanban-board' }, ...stages.map((st) => {
        const items = page.items.filter((r) => r.stage === st);
        const label = stageLabel(defs, oppPipelineFilter || 'STANDARD', st);
        const col = el('div', { class: 'kanban-col', 'data-stage': st },
          el('h4', {}, el('span', {}, label), pill(String(items.length))),
          ...items.map((r) => {
            const nxt = nextStages[r.stage];
            const cardEl = el('div', { class: 'kanban-card', draggable: isManager() && r.status === 'OPEN' ? 'true' : 'false' },
              el('strong', {}, r.name),
              el('div', { class: 'kanban-meta' }, `${fmt(r.pipelineType || 'STANDARD')} · ${fmt(r.expectedAmount)} ${fmt(r.currency)}`),
              el('div', { class: 'kanban-meta' }, `KRW ${fmt(r.expectedAmountKrw)} · 확률 ${fmt(r.probability)}%`),
              el('div', { class: 'row-actions' },
                ...(nxt && isManager() ? [el('button', { type: 'button', class: 'btn btn-secondary', onclick: async () => { await api(`/opportunities/${r.id}/stage`, { method: 'POST', version: r.version, body: { stage: nxt } }); await render(current); say(`${nxt} 단계로 이동 완료`); } }, `→ ${stageLabel(defs, r.pipelineType || 'STANDARD', nxt)}`)] : []),
                ...(r.status === 'OPEN' && isManager() ? [el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => ask('단계 변경', [{ name: 'stage', label: '단계', options: ['DISCOVERY', 'PROPOSAL', 'NEGOTIATION', 'WON', 'LOST'] }, { name: 'reasonCode', label: 'Win/Loss 사유 코드 (선택)', options: wlOptions }, { name: 'reason', label: '사유' }], (v) => api(`/opportunities/${r.id}/stage`, { method: 'POST', version: r.version, body: { ...v, reasonCode: v.reasonCode || undefined } })) }, '변경')] : []),
              ));
            if (isManager() && r.status === 'OPEN') {
              cardEl.addEventListener('dragstart', (ev) => {
                ev.dataTransfer.setData('application/json', JSON.stringify({ id: r.id, version: r.version, stage: r.stage }));
              });
            }
            return cardEl;
          }));
        if (isManager() && st !== 'OPEN') {
          col.addEventListener('dragover', (ev) => { ev.preventDefault(); col.classList.add('drag-over'); });
          col.addEventListener('dragleave', () => col.classList.remove('drag-over'));
          col.addEventListener('drop', async (ev) => {
            ev.preventDefault();
            col.classList.remove('drag-over');
            try {
              const payload = JSON.parse(ev.dataTransfer.getData('application/json') || '{}');
              if (!payload.id || payload.stage === st) return;
              const body = st === 'LOST' ? { stage: st, reason: '칸반 실주 처리' } : { stage: st };
              await api(`/opportunities/${payload.id}/stage`, { method: 'POST', version: payload.version, body });
              await render(current);
              say(`${st} 단계로 이동 완료`);
            } catch (err) {
              say(err.message, true);
            }
          });
        }
        return col;
      }));
    };
    const checklistBox = el('div', { id: 'opp-checklist-box' });
    const showChecklist = async (opp) => {
      const res = await api(`/opportunities/${opp.id}/activities`);
      checklistBox.innerHTML = '';
      const rows = (res.items || []).map((a) => ({
        ...a,
        exitLabel: a.isExitRequired ? '필수(Exit)' : '선택(Key)',
      }));
      checklistBox.append(card(`Stage 체크리스트 — ${opp.name}`, table(rows, [
        ['stage', '단계'], ['title', '활동 항목'], ['responsibility', '주체'], ['exitLabel', '구분'], ['status', '상태'],
      ], (a) => (a.status === 'DONE' ? [
        ['되돌리기', async () => { await api(`/opportunities/${opp.id}/activities/${a.id}/complete`, { method: 'POST', body: { status: 'PENDING' } }); await showChecklist(opp); say('미완료로 변경'); }],
      ] : [
        ['완료', async () => { await api(`/opportunities/${opp.id}/activities/${a.id}/complete`, { method: 'POST', body: { status: 'DONE' } }); await showChecklist(opp); say('체크리스트 완료 처리'); }],
        ['N/A', async () => { await api(`/opportunities/${opp.id}/activities/${a.id}/complete`, { method: 'POST', body: { status: 'NA' } }); await showChecklist(opp); say('해당 없음 처리'); }],
      ])), button('닫기', () => { checklistBox.innerHTML = ''; })));
    };
    const body = oppViewMode === 'kanban'
      ? kanban()
      : table(page.items, [['pipelineType', '파이프라인'], ['name', '기회명'], ['stage', '단계'], ['expectedAmount', '예상 금액'], ['currency', '통화'], ['fxRate', '환율'], ['expectedAmountKrw', 'KRW 환산'], ['probability', '확률(%)'], ['handoffStatus', 'ERP 인계']], (r) => [
        ['체크리스트', () => showChecklist(r)],
        ...(!['WON', 'LOST'].includes(r.stage) ? [['단계 변경', () => ask('단계 변경', [{ name: 'stage', label: '단계', options: ['DISCOVERY', 'PROPOSAL', 'NEGOTIATION', 'WON', 'LOST'] }, { name: 'reasonCode', label: 'Win/Loss 사유 코드 (선택)', options: wlOptions }, { name: 'reason', label: '사유' }],
          (v) => api(`/opportunities/${r.id}/stage`, { method: 'POST', version: r.version, body: { ...v, reasonCode: v.reasonCode || undefined } }))]] : []),
        ...(r.stage === 'WON' && r.handoffStatus !== 'PENDING' && r.handoffStatus !== 'ACCEPTED' ? [['ERP 인계', () => ask('ERP 인계 요청', [{ name: 'handoffType', label: '인계 유형', options: ['SALES_ORDER'] }, { name: 'note', label: '메모' }],
          (v) => api(`/opportunities/${r.id}/handoff`, { method: 'POST', version: r.version, body: v }))]] : []),
        ...(r.pipelineType === 'CHANNEL' ? [['PRM Deal', () => { partnerSubTab = 'deals'; show('partner'); }]] : []),
      ]);
    const oppCard = card('Opportunity 파이프라인', body, pipelineSel, toggleBtn, button('+ Opportunity 등록', () => ask('Opportunity 등록', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'name', label: '기회명', required: true },
      { name: 'pipelineType', label: '파이프라인', options: ['STANDARD', 'ENTERPRISE_OEM', 'CHANNEL', 'PROCUREMENT'], value: oppPipelineFilter || 'STANDARD' },
      { name: 'expectedAmount', label: '예상 금액' }, { name: 'currency', label: '통화', value: 'KRW', required: true },
      { name: 'expectedCloseDate', label: '예상 종결일', type: 'date' }, { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => fxHint(api('/opportunities', { method: 'POST', body: v })))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, oppCard, checklistBox);
  } },

  forecasts: { menu: '물량 전망', async draw() {
    const query = new URLSearchParams(forecastFilters).toString();
    const suffix = query ? `&${query}` : '';
    const [page, summary, agreementsPage] = await Promise.all([api(`/sales-forecasts?size=100${suffix}`), api(`/sales-forecasts/summary${query ? `?${query}` : ''}`), api('/sales-agreements?size=100').catch(() => ({ items: [] }))]);
    const history = el('div', {});
    const agDetail = el('div', {});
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
      ...(r.status === 'DRAFT' ? [['제출', async () => { await api(`/sales-forecasts/${r.id}/submit`, { method: 'POST', version: r.version }); await render(current); say('물량 전망 제출 완료'); }]] : []),
      ...(r.status === 'SUBMITTED' ? [['Revision', () => ask('제출 Forecast 대체', fields(r), (v) => api(`/sales-forecasts/${r.id}/supersede`, { method: 'POST', version: r.version, body: v }))]] : []),
    ]), button('조회 필터', filter), button('필터 초기화', () => { forecastFilters = {}; render(current); }), button('+ 물량 전망 등록', () => ask('물량 전망 등록', fields(), (v) => api('/sales-forecasts', { method: 'POST', body: v }))));
    const monthlyRows = summary.items.map((r) => ({ ...r, orderProgress: r, shipProgress: r }));
    const monthly = card('월별 Forecast·ERP 실적 집계', monthlyRows.length ? el('div', { class: 'ep-table-wrap' },
      el('table', { class: 'ep-table' },
        el('thead', {}, el('tr', {}, ...['전망 월', '파이프라인', '단위', '전망 수량', '수주 달성률', '출하 달성률', '전망-수주 차이', '전망-출하 차이', '건수'].map((h) => el('th', {}, h)))),
        el('tbody', {}, ...monthlyRows.map((r) => el('tr', {},
          el('td', {}, fmt(r.forecastMonth)), el('td', {}, fmt(r.pipelineType)), el('td', {}, fmt(r.uom)), el('td', {}, fmt(r.quantity)),
          el('td', {}, barCell(r.actualQuantity, r.quantity)), el('td', {}, barCell(r.shippedQuantity, r.quantity, 'ship')),
          el('td', {}, fmt(r.varianceQuantity)), el('td', {}, fmt(r.shipmentVarianceQuantity)), el('td', {}, fmt(r.recordCount)),
        ))))) : el('p', { class: 'status-line' }, '등록된 데이터가 없습니다'));
    const agCard = card('장기 공급 계약 (Sales Agreements)', table(agreementsPage.items || [], [
      ['agreementNo', '계약번호'], ['title', '계약명'], ['startDate', '시작'], ['endDate', '종료'], ['targetQuantity', '목표 수량'], ['uom', '단위'], ['targetAmountKrw', 'KRW 금액'], ['status', '상태'],
    ], (ag) => [
      ['달성률', async () => {
        const res = await api(`/sales-agreements/${ag.id}/variance`);
        const p = res.progress || {};
        agDetail.replaceChildren(card(`계약 달성률 · ${ag.agreementNo}`, el('div', { class: 'toolbar' },
          el('span', {}, `목표: ${ag.targetQuantity} ${ag.uom}`),
          el('span', {}, '전망: ', barCell(p.forecastQuantity, ag.targetQuantity)),
          el('span', {}, '수주: ', barCell(p.actualOrderQuantity, ag.targetQuantity)),
          el('span', {}, '출하: ', barCell(p.shippedQuantity, ag.targetQuantity, 'ship')))));
      }],
      ...(ag.status === 'DRAFT' && isManager() ? [['활성화', async () => { await api(`/sales-agreements/${ag.id}/activate`, { method: 'POST', version: ag.version }); await render(current); say('장기 공급 계약 활성화 완료'); }]] : []),
      ...(ag.status === 'ACTIVE' && isManager() ? [['종결', async () => { await api(`/sales-agreements/${ag.id}/close`, { method: 'POST', version: ag.version }); await render(current); say('장기 공급 계약 종결 완료'); }]] : []),
    ]), button('+ 장기 공급 계약', () => ask('장기 공급 계약 등록', [
      { name: 'agreementNo', label: '계약번호 (예: SA-2027-001)', required: true },
      { name: 'title', label: '계약명', required: true },
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true },
      { name: 'itemId', label: '품목 ID (UUID, 선택)' },
      { name: 'startDate', label: '시작일', type: 'date', required: true },
      { name: 'endDate', label: '종료일', type: 'date', required: true },
      { name: 'targetQuantity', label: '목표 수량', required: true },
      { name: 'uom', label: '단위', value: 'EA', required: true },
      { name: 'currency', label: '통화', value: 'KRW', required: true },
      { name: 'targetAmount', label: '목표 금액 (선택)' },
      { name: 'salesOrgCode', label: '영업 조직 코드' },
    ], (v) => fxHint(api('/sales-agreements', { method: 'POST', body: v })))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, agCard, agDetail, list, monthly, history);
  } },

  contacts: { menu: 'MDM', async draw() {
    const [{ items: contacts }, accountsPage, itemsPage, ratesPage, profilesPage, mdmQuality, mdmDups, kpiTargetsPage, wlCodesPage, stageTplPage] = await Promise.all([
      api('/contacts?size=100'), // 페이지 응답(e5b30bf)
      api(`/accounts?size=100${window.__acctRoleFilter ? `&role=${window.__acctRoleFilter}` : ''}`).catch(() => ({ items: [] })),
      api('/items?size=100').catch(() => ({ items: [] })),
      api('/exchange-rates?size=100').catch(() => ({ items: [] })),
      api('/partner/profiles?size=100').catch(() => ({ items: [] })),
      api('/mdm/quality').catch(() => null),
      api('/mdm/duplicates').catch(() => ({ accounts: [], contacts: [], leads: [] })),
      api('/kpis/targets').catch(() => ({ items: [] })),
      api('/win-loss-codes').catch(() => ({ items: [] })),
      api('/stage-templates').catch(() => ({ items: [] })),
    ]);
    const timeline = el('div', {});
    const roleFilterBtns = ['', 'CUSTOMER', 'PARTNER', 'BOTH'].map((code) => {
      const label = code === '' ? '전체' : code === 'BOTH' ? '겸용 (Customer+Partner)' : code;
      const b = el('button', { type: 'button', class: `dash-tab-btn${(window.__acctRoleFilter || '') === code ? ' active' : ''}` }, label);
      b.addEventListener('click', () => { window.__acctRoleFilter = code; render(current); });
      return b;
    });
    const roleBadge = (a) => el('span', {},
      ...(a.isCustomer ? [pill('Customer'), ' '] : []),
      ...(a.isPartner ? [pill(a.partnerTier ? `Partner·${a.partnerTier}` : 'Partner')] : []),
      ...(!a.isCustomer && !a.isPartner ? [pill('Prospect')] : []));
    const editRoles = (id, cur = {}) => ask('거래처 역할·관계 설정', [
      { name: 'isCustomer', label: 'Customer 역할', options: ['true', 'false'], value: String(cur.isCustomer !== false) },
      { name: 'isPartner', label: 'Partner 역할', options: ['true', 'false'], value: String(Boolean(cur.isPartner)) },
      { name: 'isProspect', label: 'Prospect 여부', options: ['true', 'false'], value: String(Boolean(cur.isProspect)) },
      { name: 'customerSegment', label: '고객 세그먼트 (선택)', value: cur.customerSegment || '' },
      { name: 'partnerTier', label: '파트너 등급 (선택)', options: ['', 'BRONZE', 'SILVER', 'GOLD', 'PLATINUM'], value: cur.partnerTier || '' },
      { name: 'partnerChannelType', label: '파트너 채널 (선택)', options: ['', 'DISTRIBUTOR', 'RESELLER', 'SI', 'AGENCY', 'OTHER'], value: cur.partnerChannelType || '' },
      { name: 'notes', label: '메모', multiline: true, value: cur.notes || '' },
    ], (v) => api(`/accounts/${id}/roles`, {
      method: 'PATCH',
      body: {
        ...v,
        isCustomer: v.isCustomer === 'true',
        isPartner: v.isPartner === 'true',
        isProspect: v.isProspect === 'true',
      },
    }));
    const showAccount = async (r) => {
      const [account, items, desc] = await Promise.all([
        api(`/accounts/${r.erpCustomerId}`),
        api(`/accounts/${r.erpCustomerId}/timeline`),
        api(`/accounts/hierarchy/${r.erpCustomerId}/descendants`).catch(() => ({ items: [] })),
      ]);
      const a = account.account || {};
      const h = account.hierarchy;
      const rel = account.relationship || {};
      const summary = el('div', { class: 'toolbar' },
        el('span', {}, `거래처 코드: ${fmt(a.customerCode)}`),
        el('span', {}, `국가: ${fmt(a.countryCode)}`),
        el('span', {}, `통화: ${fmt(a.currency)}`),
        el('span', {}, `상태: ${fmt(a.status)}`),
        roleBadge(rel));
      const roleBtn = isManager() ? button('역할 변경', () => editRoles(r.erpCustomerId, rel)) : null;
      const hierarchy = h ? el('p', { class: 'status-line' }, `계층: ${fmt(h.level)} · 상위 거래처: ${fmt(h.parentErpCustomerId) || '최상위'}`)
        : el('p', { class: 'status-line' }, 'CRM 계층 정보가 없습니다');
      const descList = (desc?.items || []).length
        ? el('div', {}, el('strong', { style: 'font-size:0.84rem' }, `하위 계층 (${desc.items.length})`), el('ul', { class: 'tree-list' }, ...desc.items.map((d) => el('li', {}, `[${fmt(d.level)}] ${fmt(d.erpCustomerId)} (${fmt(d.countryCode || '-')})`))))
        : el('p', { class: 'status-line' }, '하위 거래처 없음');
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
      timeline.replaceChildren(card(`Account 360 · ${fmt(a.customerName) || r.fullName}`, el('div', {}, summary, hierarchy, descList,
        items.items?.length
          ? el('ul', { class: 'timeline' }, ...items.items.map((t) => el('li', {}, `${fmt(t.occurredAt)} [${t.sourceSystem}] ${t.summary}`)))
          : el('p', { class: 'status-line' }, '타임라인 기록이 없습니다')), ...[roleBtn, addHierarchy, editHierarchy].filter(Boolean)));
    };
    const accountsTable = (accountsPage.items || []).length
      ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
        el('thead', {}, el('tr', {}, ...['거래처 코드', '거래처명', '국가', '통화', '역할 (Customer/Partner)', '세그먼트/채널', '작업'].map((h) => el('th', {}, h)))),
        el('tbody', {}, ...(accountsPage.items || []).map((a) => el('tr', {},
          el('td', {}, fmt(a.customerCode)),
          el('td', {}, fmt(a.customerName)),
          el('td', {}, fmt(a.countryCode || '-')),
          el('td', {}, fmt(a.currency || '-')),
          el('td', {}, roleBadge(a)),
          el('td', {}, [a.customerSegment, a.partnerChannelType].filter(Boolean).join(' / ') || '-'),
          el('td', {}, el('div', { class: 'row-actions' },
            el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => showAccount({ erpCustomerId: a.erpCustomerId, fullName: a.customerName }) }, 'Account 360'),
            ...(a.isPartner ? [el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => { partnerSubTab = 'eval'; show('partner'); } }, 'PRM 등급/리베이트')] : []),
            ...(isManager() ? [el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => editRoles(a.erpCustomerId, a) }, '역할 설정')] : []),
          )))))))
      : el('p', { class: 'status-line' }, '조건에 맞는 거래처가 없습니다');
    const unifiedAccounts = card('통합 거래처 마스터 (Customer · Partner)', el('div', { style: 'display:flex;flex-direction:column;gap:10px' },
      el('div', { class: 'dash-tabs', role: 'tablist' }, ...roleFilterBtns),
      accountsTable));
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
    const itemMasterCard = card('품목 마스터 (MDM 읽기 전용 Projection)', table(itemsPage.items || [], [
      ['itemCode', '품목 코드'], ['itemName', '품목명'], ['uom', '단위'], ['status', '상태'], ['lastEventAt', '최근 동기화'],
    ], () => []));
    const registerRate = (r = {}) => ask('환율 등록·수정', [
      { name: 'currency', label: '통화 (예: USD)', value: r.currency, required: true },
      { name: 'rateDate', label: '환율일', type: 'date', value: r.rateDate || new Date().toISOString().slice(0, 10), required: true },
      { name: 'rateToKrw', label: '1 통화당 KRW', value: r.rateToKrw, required: true },
    ], ({ currency, rateDate, rateToKrw }) => api(`/exchange-rates/${encodeURIComponent(currency.toUpperCase())}/${encodeURIComponent(rateDate)}`, { method: 'PUT', body: { rateToKrw } }));
    const downloadFxTemplate = () => {
      const csv = 'currency,rateDate,rateToKrw\nUSD,2027-01-02,1400.50\nEUR,2027-01-02,1510.25\nJPY,2027-01-02,9.45\n';
      const url = URL.createObjectURL(new Blob([`\uFEFF${csv}`], { type: 'text/csv;charset=utf-8;' }));
      const a = el('a', { href: url, download: 'ax-crm-fx-template.csv' });
      document.body.append(a); a.click(); a.remove(); URL.revokeObjectURL(url);
    };
    const uploadFxCsv = () => {
      const input = el('input', { type: 'file', accept: '.csv,.txt' });
      input.addEventListener('change', async () => {
        const file = input.files?.[0];
        if (!file) return;
        try {
          const text = await file.text();
          const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
          const bodyLines = lines[0]?.toLowerCase().includes('currency') ? lines.slice(1) : lines;
          const rows = bodyLines.map((l, i) => {
            const [cur, rateDate, rateToKrw] = l.split(',').map((s) => s.trim());
            if (!cur || !rateDate || !rateToKrw) throw new Error(`CSV ${i + 1}행 형식 오류: currency,rateDate,rateToKrw`);
            return { currency: cur, rateDate, rateToKrw };
          });
          const res = await api('/exchange-rates/import', { method: 'POST', body: { rows } });
          await render(current);
          say(`환율 CSV 업로드 완료: 반영 ${res.applied}건 (KRW 제외 ${res.skippedKrw}건)`);
        } catch (err) {
          say(err.message, true);
        }
      });
      input.click();
    };
    const syncFxErp = async () => {
      try {
        const res = await api('/exchange-rates/sync-erp', { method: 'POST', body: { rows: [] } });
        await render(current);
        say(`ERP 환율 동기화 완료: 반영 ${res.applied}건`);
      } catch (err) {
        say(err.message, true);
      }
    };
    const rateMasterCard = card('환율 기준정보 (KRW 기준·일자별)', table(ratesPage.items || [], [
      ['currency', '통화'], ['rateDate', '환율일'], ['rateToKrw', '1 통화당 KRW'], ['updatedBy', '등록방식/수정자'], ['updatedAt', '수정'],
    ], (r) => (isAdmin() ? [['수정', () => registerRate(r)]] : [])),
    ...(isAdmin() ? [
      button('양식 다운로드', downloadFxTemplate),
      button('CSV 업로드', uploadFxCsv),
      button('ERP 환율 동기화', syncFxErp),
      button('+ 환율 등록', () => registerRate()),
    ] : []));
    const partnerMasterCard = card('파트너 등급·연간 목표 (MDM / PRM 프로그램)', table(profilesPage.items || [], [
      ['partnerUserId', '파트너 ID'], ['tier', '등급'], ['regionCode', '권역'], ['fiscalYear', '회계연도'], ['annualQuotaKrw', '연간 목표(KRW)'], ['status', '상태'],
    ], () => []), ...(isManager() ? [button('+ 파트너 등급/목표', () => ask('파트너 등급·목표 등록', [
      { name: 'partnerUserId', label: '파트너 사용자 ID', required: true },
      { name: 'tier', label: '등급', options: ['BRONZE', 'SILVER', 'GOLD', 'PLATINUM'], value: 'GOLD', required: true },
      { name: 'fiscalYear', label: '회계연도', type: 'number', value: String(new Date().getFullYear()), required: true },
      { name: 'annualQuotaKrw', label: '연간 목표 금액(KRW)', required: true },
      { name: 'regionCode', label: '담당 권역 코드' },
    ], (v) => api('/partner/profiles', { method: 'PUT', body: v })))] : []));
    const pctText = (num, den) => (den > 0 ? `${Math.round((num / den) * 100)}%` : '-');
    const q = mdmQuality || { accounts: {}, contacts: {}, items: {}, userProfilesCached: 0, recentAudits: [] };
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const scores = q.scores || {};
    const scoreKpis = el('div', { class: 'ep-kpi-grid' },
      kpi('완전성 (Completeness)', scores.completeness == null ? '-' : `${scores.completeness}%`, '필수 속성 채움률 (국가·이메일·역할)'),
      kpi('유효성 (Validity)', scores.validity == null ? '-' : `${scores.validity}%`, '형식 검증 통과율 (이메일·동의)'),
      kpi('정확성 (Accuracy)', scores.accuracy == null ? '-' : `${scores.accuracy}%`, '활성 품목·정합 비율'));
    const qualityKpis = el('div', { class: 'ep-kpi-grid' },
      kpi('거래처 계층·역할', `${q.accounts.withHierarchy ?? 0} / ${q.accounts.withRelationship ?? 0}`, `전체 ${q.accounts.total ?? 0}건 (국가 ${pctText(q.accounts.withCountry ?? 0, q.accounts.total ?? 0)})`),
      kpi('담당자 이메일 완성도', pctText(q.contacts.withEmail ?? 0, q.contacts.total ?? 0), `전체 ${q.contacts.total ?? 0}건 · 동의 완료 ${q.contacts.consentGranted ?? 0}건`),
      kpi('품목 활성 비율', pctText(q.items.activeCount ?? 0, q.items.total ?? 0), `활성 ${q.items.activeCount ?? 0} / 전체 ${q.items.total ?? 0}건`),
      kpi('실명 캐시 사용자', q.userProfilesCached ?? 0, `crm.user_profiles 동기화`));
    const dupCard = card('중복 탐지 결과 (Matching Rules)', el('div', { style: 'display:flex;flex-direction:column;gap:12px' },
      el('strong', { style: 'font-size:0.86rem' }, `중복 거래처 (${(mdmDups.accounts || []).length}그룹)`),
      table((mdmDups.accounts || []).map((d) => ({ ...d, idList: (d.ids || []).join(', ') })), [['matchKey', '매칭 키(명칭)'], ['count', '중복 수'], ['idList', '대상 ID']], () => []),
      el('strong', { style: 'font-size:0.86rem' }, `중복 담당자 (${(mdmDups.contacts || []).length}그룹)`),
      table((mdmDups.contacts || []).map((d) => ({ ...d, idList: (d.ids || []).join(', ') })), [['matchKey', '매칭 키(이메일)'], ['count', '중복 수'], ['idList', '대상 ID']], (d) => (isManager() && (d.ids || []).length >= 2 ? [
        ['병합', () => ask('담당자 중복 병합', [
          { name: 'masterContactId', label: '마스터 담당자 ID (유지)', value: d.ids[0], required: true },
          { name: 'duplicateContactId', label: '중복 담당자 ID (삭제·이관)', value: d.ids[1], required: true },
        ], (v) => api('/mdm/contacts/merge', { method: 'POST', body: v }))],
      ] : [])),
      el('strong', { style: 'font-size:0.86rem' }, `중복 Lead (${(mdmDups.leads || []).length}그룹)`),
      table((mdmDups.leads || []).map((d) => ({ ...d, idList: (d.ids || []).join(', ') })), [['matchKey', '매칭 키(잠재고객명)'], ['count', '중복 수'], ['idList', '대상 ID']], () => [])));
    const auditCard = card('MDM 변경·거버넌스 감사 이력 (최근 10건)', (q.recentAudits || []).length
      ? el('ul', { class: 'timeline' }, ...q.recentAudits.map((a) => el('li', {}, `${fmt(a.createdAt)} [${a.action}] ${a.resource} (${a.resourceId})${a.reason ? ` · ${a.reason}` : ''}`)))
      : el('p', { class: 'status-line' }, 'MDM 감사 이력이 없습니다'));
    const qualityView = el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, scoreKpis, qualityKpis, dupCard, auditCard);
    const kpiCodes = ['LEAD_CREATED_CNT', 'LEAD_QUAL_RATE', 'LEAD_CONV_RATE', 'OPP_CREATED_CNT', 'OPP_CREATED_AMT', 'WIN_RATE', 'STAGE_LEAD_TIME'];
    const editKpiTarget = (r = {}) => ask(r.id ? 'KPI 목표 기준 수정' : 'KPI 목표 기준 등록', [
      { name: 'kpiCode', label: 'KPI 코드', options: kpiCodes, value: r.kpiCode || 'LEAD_CREATED_CNT', required: true },
      { name: 'period', label: '기간 (YYYY-MM)', value: r.period || new Date().toISOString().slice(0, 7), required: true },
      { name: 'targetValue', label: '목표 값', type: 'number', value: String(r.targetValue ?? 20), required: true },
      { name: 'warnThresholdPct', label: '주의 임계치 (%)', type: 'number', value: String(r.warnThresholdPct ?? 80) },
    ], (v) => api('/kpis/targets', {
      method: 'PUT',
      body: { kpiCode: v.kpiCode, period: v.period, targetValue: Number(v.targetValue), warnThresholdPct: Number(v.warnThresholdPct || 80) },
    }));
    const editWlCode = (r = {}) => ask(r.id ? 'Win/Loss 사유 코드 수정' : 'Win/Loss 사유 코드 등록', [
      { name: 'code', label: '코드 (예: WIN_PRICE)', value: r.code || '', required: true },
      { name: 'group', label: '구분', options: ['WIN', 'LOSS'], value: r.group || 'WIN', required: true },
      { name: 'factor', label: '요인', options: ['INTERNAL', 'EXTERNAL'], value: r.factor || 'INTERNAL', required: true },
      { name: 'label', label: '사유 설명', value: r.label || '', required: true },
      { name: 'sortOrder', label: '정렬 순서', type: 'number', value: String(r.sortOrder ?? 100) },
      { name: 'isActive', label: '활성', options: ['true', 'false'], value: String(r.isActive !== false) },
    ], (v) => api('/win-loss-codes', {
      method: 'PUT',
      body: { code: v.code, group: v.group, factor: v.factor, label: v.label, sortOrder: Number(v.sortOrder || 100), isActive: v.isActive === 'true' },
    }));
    const editTpl = (r = {}) => ask(r.id ? 'Stage 체크리스트 수정' : 'Stage 체크리스트 등록', [
      { name: 'stage', label: '단계', options: ['DISCOVERY', 'PROPOSAL', 'NEGOTIATION', 'WON'], value: r.stage || 'DISCOVERY', required: true },
      { name: 'activityCode', label: '활동 코드 (예: RFP_RECEIVED)', value: r.activityCode || '', required: true },
      { name: 'title', label: '활동 항목명', value: r.title || '', required: true },
      { name: 'responsibility', label: '담당 주체', options: ['CRM', 'PARTNER', 'INTERNAL'], value: r.responsibility || 'INTERNAL', required: true },
      { name: 'isExitRequired', label: '필수 Exit 여부', options: ['true', 'false'], value: String(Boolean(r.isExitRequired)) },
      { name: 'sortOrder', label: '정렬 순서', type: 'number', value: String(r.sortOrder ?? 100) },
      { name: 'isActive', label: '활성', options: ['true', 'false'], value: String(r.isActive !== false) },
    ], (v) => api('/stage-templates', {
      method: 'PUT',
      body: { stage: v.stage, activityCode: v.activityCode, title: v.title, responsibility: v.responsibility, isExitRequired: v.isExitRequired === 'true', sortOrder: Number(v.sortOrder || 100), isActive: v.isActive === 'true' },
    }));
    const kpiCriteriaCard = card('KPI 목표 기준 (기본값 자동 적용 · 기간별 커스텀)', table(kpiTargetsPage.items || [], [
      ['kpiCode', 'KPI 코드'], ['period', '기간'], ['targetValue', '목표 값'], ['warnThresholdPct', '주의(%)'], ['updatedBy', '수정자'],
    ], (r) => (isManager() ? [
      ['수정', () => editKpiTarget(r)],
      ['삭제', async () => { await api(`/kpis/targets/${r.id}`, { method: 'DELETE' }); await render(current); say('KPI 목표 기준 삭제 완료'); }],
    ] : [])), ...(isManager() ? [button('+ KPI 기준 등록', () => editKpiTarget())] : []));
    const wlCriteriaCard = card('Win/Loss 표준 사유 코드 (기본 14종 자동 시드)', table(wlCodesPage.items || [], [
      ['group', '구분'], ['factor', '요인'], ['code', '코드'], ['label', '설명'], ['sortOrder', '순서'], ['isActive', '활성'],
    ], (r) => (isManager() ? [
      ['수정', () => editWlCode(r)],
      ['삭제', async () => { await api(`/win-loss-codes/${r.id}`, { method: 'DELETE' }); await render(current); say('사유 코드 삭제 완료'); }],
    ] : [])), ...(isManager() ? [button('+ 사유 코드 등록', () => editWlCode())] : []));
    const tplCriteriaCard = card('Stage 체크리스트 템플릿 (기본 15종 자동 시드)', table(stageTplPage.items || [], [
      ['stage', '단계'], ['activityCode', '코드'], ['title', '활동 항목'], ['responsibility', '주체'], ['isExitRequired', '필수(Exit)'], ['isActive', '활성'],
    ], (r) => (isManager() ? [
      ['수정', () => editTpl(r)],
      ['삭제', async () => { await api(`/stage-templates/${r.id}`, { method: 'DELETE' }); await render(current); say('체크리스트 템플릿 삭제 완료'); }],
    ] : [])), ...(isManager() ? [button('+ 체크리스트 등록', () => editTpl())] : []));
    const salesCriteriaView = el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpiCriteriaCard, wlCriteriaCard, tplCriteriaCard);
    const mdmTabs = [
      ['accounts', '거래처 마스터 (Account/Partner)', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, unifiedAccounts, timeline)],
      ['contacts', '담당자 마스터 (Contact)', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, list, timeline)],
      ['items', '품목 마스터 (Product)', itemMasterCard],
      ['rates', '환율 기준정보 (FX)', rateMasterCard],
      ['partner-master', '파트너 등급·프로그램', partnerMasterCard],
      ['sales-criteria', '영업 기준정보 (KPI·사유·체크리스트)', salesCriteriaView],
      ['quality', '데이터 품질·중복 관리', qualityView],
    ];
    const activeMdm = mdmTabs.some(([k]) => k === mdmSubTab) ? mdmSubTab : 'accounts';
    const mdmSwitcher = el('div', { class: 'dash-tabs', role: 'tablist', 'aria-label': 'MDM 마스터 데이터 메뉴', style: 'flex-wrap:wrap' },
      ...mdmTabs.map(([k, label]) => el('button', {
        type: 'button',
        class: `dash-tab-btn${k === activeMdm ? ' active' : ''}`,
        onclick: () => { mdmSubTab = k; render(current); },
      }, label)));
    const activeMdmBody = mdmTabs.find(([k]) => k === activeMdm)[2];
    return el('div', { style: 'display:flex;flex-direction:column;gap:16px' }, mdmSwitcher, activeMdmBody);
  } },

  daily: { menu: '영업일보', async draw() {
    const [page, approvalsPage] = await Promise.all([
      api('/daily-reports?size=100'),
      api('/approvals?size=100').catch(() => ({ items: [] })),
    ]);
    const reportCard = card('영업일보 (세일즈포인트)', table(page.items, [
      ['reportDate', '일자'], ['ownerId', '작성자'], ['interactionCount', '활동 건수'], ['summary', '업무 요약'], ['status', '상태'], ['reviewerId', '검토자'], ['reviewComment', '검토 의견'],
    ], (r) => [
      ...(r.status === 'DRAFT' ? [
        ['수정', () => ask('영업일보 수정', [
          { name: 'summary', label: '업무 요약', multiline: true, required: true, value: r.summary || '' },
          { name: 'nextPlan', label: '익일 계획', multiline: true, value: r.nextPlan || '' },
          { name: 'issues', label: '이슈/지원 요청', multiline: true, value: r.issues || '' },
        ], (v) => api(`/daily-reports/${r.id}`, { method: 'PATCH', version: r.version, body: v }))],
        ['제출', async () => { await api(`/daily-reports/${r.id}/submit`, { method: 'POST', version: r.version }); await render(current); say('영업일보 제출 완료'); }],
      ] : []),
      ...(r.status === 'SUBMITTED' && isManager() ? [
        ['검토', () => ask('영업일보 검토', [{ name: 'comment', label: '검토 의견', multiline: true }], (v) => api(`/daily-reports/${r.id}/review`, { method: 'POST', version: r.version, body: v }))],
      ] : []),
    ]), button('+ 영업일보 작성', () => ask('영업일보 작성', [
      { name: 'reportDate', label: '일자', type: 'date', value: new Date().toISOString().slice(0, 10), required: true },
      { name: 'salesOrgCode', label: '영업 조직 코드' },
      { name: 'businessUnitCode', label: '사업부 코드' },
      { name: 'summary', label: '업무 요약', multiline: true, required: true },
      { name: 'nextPlan', label: '익일 계획', multiline: true },
      { name: 'issues', label: '이슈/지원 요청', multiline: true },
    ], (v) => api('/daily-reports', { method: 'POST', body: v }))));
    const approvalCard = card('품의·샘플·승인원', table(approvalsPage.items || [], [
      ['category', '구분'], ['title', '제목'], ['requestedAmount', '요청 금액'], ['currency', '통화'], ['requesterId', '기안자'], ['status', '상태'], ['approverId', '결재자'], ['decisionComment', '의견'],
    ], (a) => [
      ...(a.status === 'DRAFT' || a.status === 'REJECTED' ? [['상신', async () => { await api(`/approvals/${a.id}/submit`, { method: 'POST', version: a.version }); await render(current); say('품의 상신 완료'); }]] : []),
      ...(a.status === 'PENDING' && isManager() ? [
        ['승인', () => ask('품의 승인', [{ name: 'comment', label: '승인 의견' }], (v) => api(`/approvals/${a.id}/review`, { method: 'POST', version: a.version, body: { decision: 'APPROVE', ...v } }))],
        ['반려', () => ask('품의 반려', [{ name: 'comment', label: '반려 사유', required: true }], (v) => api(`/approvals/${a.id}/review`, { method: 'POST', version: a.version, body: { decision: 'REJECT', ...v } }))],
      ] : []),
    ]), button('+ 품의/승인원 작성', () => ask('품의/승인원 작성', [
      { name: 'category', label: '구분', options: ['SAMPLE', 'DISCOUNT', 'SPECIAL_PRICE', 'CONTRACT', 'EXPENSE', 'OTHER'], value: 'SAMPLE', required: true },
      { name: 'title', label: '제목', required: true },
      { name: 'requestedAmount', label: '요청 금액 (선택)' },
      { name: 'currency', label: '통화', value: 'KRW' },
      { name: 'salesOrgCode', label: '영업 조직 코드' },
      { name: 'body', label: '상세 내용', multiline: true, required: true },
    ], (v) => api('/approvals', { method: 'POST', body: v }))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, reportCard, approvalCard);
  } },

  requests: { menu: '서비스 요청', async draw() {
    const [{ items }, summary] = await Promise.all([
      api('/service-requests?size=100'),
      api('/service-requests/summary').catch(() => ({ total: 0, openCount: 0, overdueCount: 0, slaComplianceRate: null })),
    ]);
    const slaPanel = el('div', {});
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const kpis = el('div', { class: 'ep-kpi-grid' },
      kpi('전체 요청', summary.total ?? 0, '범위 내 전체'),
      kpi('미해결 요청', summary.openCount ?? 0, 'SLA 관리 대상'),
      kpi('SLA 초과', summary.overdueCount ?? 0, '해결 기한 경과'),
      kpi('SLA 준수율', summary.slaComplianceRate == null ? '-' : `${summary.slaComplianceRate}%`, '전체 대비'));
    const showSla = async (r) => {
      const res = await api(`/service-requests/${r.id}/sla-events`);
      slaPanel.replaceChildren(card(`SLA 이력 · ${r.title}`, (res.items || []).length
        ? el('ul', { class: 'timeline' }, ...res.items.map((e) => el('li', {}, `${fmt(e.occurredAt)} [${e.eventType}] ${JSON.stringify(e.detail || {})}`)))
        : el('p', { class: 'status-line' }, 'SLA 이력이 없습니다')));
    };
    const list = card('서비스 요청·SLA', table(items, [['title', '제목'], ['priority', '우선순위'], ['status', '상태'], ['assigneeId', '담당'], ['responseDueAt', '응답 기한'], ['resolutionDueAt', '해결 기한']], (r) => [
      ['SLA 이력', () => showSla(r)],
      ...(['NEW', 'TRIAGED'].includes(r.status) ? [['배정', () => ask('서비스 요청 배정', [{ name: 'queue', label: '큐', required: true }, { name: 'assigneeId', label: '담당자 ID', required: true }],
        (v) => api(`/service-requests/${r.id}/assign`, { method: 'POST', version: r.version, body: v }))]] : []),
      ...(['TRIAGED', 'IN_PROGRESS', 'WAITING_CUSTOMER'].includes(r.status) ? [['상태 변경', () => ask('상태 변경', [{ name: 'status', label: '상태', options: ['IN_PROGRESS', 'WAITING_CUSTOMER'] }, { name: 'reason', label: '사유' }],
        (v) => api(`/service-requests/${r.id}/status`, { method: 'POST', version: r.version, body: v }))]] : []),
      ...(['IN_PROGRESS', 'WAITING_CUSTOMER'].includes(r.status) ? [['해결', () => ask('해결 처리', [{ name: 'resolutionCode', label: '해결 코드', required: true }, { name: 'resolutionNote', label: '해결 내용', multiline: true, required: true }],
        (v) => api(`/service-requests/${r.id}/resolve`, { method: 'POST', version: r.version, body: v }))]] : []),
      ...(r.status === 'RESOLVED' ? [['종결', async () => { await api(`/service-requests/${r.id}/close`, { method: 'POST', version: r.version }); await render(current); say('종결 완료'); }]] : []),
    ]), button('+ 서비스 요청 접수', () => ask('서비스 요청 접수', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'title', label: '제목', required: true },
      { name: 'description', label: '내용', multiline: true, required: true }, { name: 'priority', label: '우선순위', options: PRIORITY },
    ], (v) => api('/service-requests', { method: 'POST', body: v }))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpis, list, slaPanel);
  } },

  claims: { menu: '고객 클레임', async draw() {
    const [{ items }, summary] = await Promise.all([
      api('/customer-claims?size=100'),
      api('/customer-claims/summary').catch(() => ({ total: 0, receivedCount: 0, triagedCount: 0, referredCount: 0, responseReadyCount: 0, closedCount: 0 })),
    ]);
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const kpis = el('div', { class: 'ep-kpi-grid' },
      kpi('전체 클레임', summary.total ?? 0, '범위 내 전체'),
      kpi('접수/분류', (summary.receivedCount ?? 0) + (summary.triagedCount ?? 0), `접수 ${summary.receivedCount ?? 0} · 분류 ${summary.triagedCount ?? 0}`),
      kpi('QMS 조사 중', summary.referredCount ?? 0, 'QMS Case 연계'),
      kpi('회신 준비', summary.responseReadyCount ?? 0, `종결 ${summary.closedCount ?? 0}건`));
    const list = card('고객 클레임·QMS 이관', table(items, [['title', '제목'], ['severity', '심각도'], ['status', '상태'], ['qmsCaseId', 'QMS 사례'], ['customerCommunicationStatus', '고객 회신']], (r) => [
      ...(r.status === 'RECEIVED' ? [['분류(Triage)', async () => { await api(`/customer-claims/${r.id}/triage`, { method: 'POST', version: r.version }); await render(current); say('클레임 분류 완료'); }]] : []),
      ...(['RECEIVED', 'TRIAGED'].includes(r.status) ? [['QMS 이관', async () => { await api(`/customer-claims/${r.id}/refer-to-qms`, { method: 'POST', version: r.version }); await render(current); say('QMS 이관 요청 완료'); }]] : []),
      ...(r.status === 'RESPONSE_READY' ? [['종결', () => ask('클레임 종결', [{ name: 'customerResponse', label: '고객 회신 내용', multiline: true, required: true }],
        (v) => api(`/customer-claims/${r.id}/close`, { method: 'POST', version: r.version, body: v }))]] : []),
    ]), button('+ 클레임 접수', () => ask('고객 클레임 접수', [
      { name: 'erpCustomerId', label: 'ERP 고객 ID (UUID)', required: true }, { name: 'productId', label: '제품 ID (UUID)' },
      { name: 'title', label: '제목', required: true }, { name: 'description', label: '내용', multiline: true, required: true },
      { name: 'severity', label: '심각도', options: PRIORITY },
    ], (v) => api('/customer-claims', { method: 'POST', body: v }))));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpis, list);
  } },

  analytics: { menu: '영업 분석', async draw() {
    // 기회는 /dashboards/pipeline·/dashboards/executive 집계를 쓰고, 서비스 요청·클레임·인사이트는 페이지 응답({ items })이다.
    const [pipeline, exec, srSum, clSum, insightsPage, kpiSum, meeting, reportsPage] = await Promise.all([
      api('/dashboards/pipeline'),
      api('/dashboards/executive').catch(() => ({ activeAgreements: 0, pendingApprovals: 0, proposedInsights: 0, activeRoutingRules: 0 })),
      api('/service-requests/summary').catch(() => ({ openCount: 0, slaComplianceRate: null })),
      api('/customer-claims/summary').catch(() => ({ referredCount: 0, responseReadyCount: 0 })),
      api('/insights?size=100'),
      api('/kpis/summary').catch(() => ({ period: '', items: [] })),
      api('/sales-meeting').catch(() => ({ stages: [], topDeals: [], winLoss: [] })),
      api('/reports?size=20').catch(() => ({ items: [] })),
    ]);
    const insights = insightsPage.items;
    const open = pipeline.items.filter((o) => o.status === 'OPEN');
    const openCount = open.reduce((sum, row) => sum + Number(row.opportunityCount || 0), 0);
    const wonCount = pipeline.items.filter((o) => o.stage === 'WON').reduce((sum, row) => sum + Number(row.opportunityCount || 0), 0);
    const kpi = (label, value, note) => el('div', { class: 'ep-kpi-card' }, el('span', {}, label), el('strong', {}, String(value)), el('small', {}, note));
    const kpis = el('div', { class: 'ep-kpi-grid' },
      kpi('진행 중 기회', openCount, `전체 ${pipeline.total.opportunityCount}건`),
      kpi('수주(WON)', wonCount, 'CRM 전체 원장 기준'),
      kpi('SLA 준수율', srSum.slaComplianceRate == null ? '-' : `${srSum.slaComplianceRate}%`, `미해결 ${srSum.openCount ?? 0}건`),
      kpi('QMS 회신 대기/준비', `${clSum.referredCount ?? 0} / ${clSum.responseReadyCount ?? 0}`, '클레임 연계 현황'),
      kpi('활성 장기 공급 계약', exec.activeAgreements ?? 0, `자동 배정 규칙 ${exec.activeRoutingRules ?? 0}건`),
      kpi('결재 대기 품의', exec.pendingApprovals ?? 0, `AI 검토 대기 ${exec.proposedInsights ?? 0}건`));
    const exportCsv = () => {
      const lines = [['stage', 'status', 'opportunityCount', 'expectedAmount', 'weightedAmount'].join(',')];
      for (const r of pipeline.items) lines.push([r.stage, r.status, r.opportunityCount, r.expectedAmount, r.weightedAmount].join(','));
      const url = URL.createObjectURL(new Blob([`\uFEFF${lines.join('\n')}`], { type: 'text/csv;charset=utf-8;' }));
      const a = el('a', { href: url, download: 'ax-crm-pipeline-summary.csv' });
      document.body.append(a); a.click(); a.remove(); URL.revokeObjectURL(url);
    };
    const pipelineSummary = card('파이프라인 단계별 요약', table(pipeline.items, [
      ['stage', '단계'], ['status', '상태'], ['opportunityCount', '기회 수'], ['expectedAmount', '예상 금액'], ['weightedAmount', '가중 금액'],
    ], () => []), button('CSV 내보내기', exportCsv));
    const byPipelineSummary = card('파이프라인 유형별 현황', table(pipeline.byPipeline || [], [
      ['pipelineType', '파이프라인'], ['opportunityCount', '전체'], ['openCount', '진행 중'], ['wonCount', '수주'], ['expectedAmount', '예상 금액'], ['weightedAmount', '가중 금액'],
    ], () => []));
    const proposals = card('AI 제안 검토 (사람 승인 필수)', table(insights, [['insightType', '유형'], ['content', '제안'], ['confidence', '신뢰도'], ['status', '상태']], (r) => r.status !== 'PROPOSED' ? [] : [
      ['수용', async () => { await api(`/insights/${r.id}/accept`, { method: 'POST', version: r.version }); await render(current); say('제안 수용 완료'); }],
      ['거절', () => ask('제안 거절', [{ name: 'reason', label: '거절 사유', required: true }], (v) => api(`/insights/${r.id}/reject`, { method: 'POST', version: r.version, body: v }))],
    ]), button('+ AI 인사이트 분석 실행', async () => {
      const res = await api('/insights/generate', { method: 'POST' });
      await render(current);
      say(`AI 인사이트 ${res.generatedCount || 0}건 생성 (${res.engine || 'rule-engine'})`);
    }));
    // PRM 지표(매니저·관리자): 데이터 범위 안 전체 기간 합계, 분모 0이면 '-'
    const m = isManager() ? await api('/partner/metrics').catch(() => null) : null;
    const pct = (v) => (v === null || v === undefined ? '-' : `${v}%`);
    const total = (rows) => rows.reduce((n, r) => n + r.count, 0);
    const prm = m && el('div', { class: 'ep-kpi-grid' },
      kpi('Deal 승인율', pct(m.dealRegistrations.approvalRate), `등록 ${total(m.dealRegistrations.byStatus)}건`),
      kpi('Deal 전환율', pct(m.dealRegistrations.conversionRate), '승인 건 중 Opportunity 전환'),
      kpi('Lead 배정 수락률', pct(m.leadAssignments.acceptanceRate), `배정 ${total(m.leadAssignments.byStatus)}건`),
      kpi('견적 승인율', pct(m.quotes.approvalRate), `견적 ${total(m.quotes.byStatus)}건`));
    const kpiTrendBox = el('div', { id: 'kpi-trend-box' });
    const showKpiTrend = async (k) => {
      const year = new Date().getFullYear();
      const tr = await api(`/kpis/${encodeURIComponent(k.kpiCode)}/trend?year=${year}`);
      const months = tr.months || [];
      const maxVal = Math.max(1, ...months.flatMap((m) => [Number(m.actual || 0), Number(m.target || 0)]));
      const ns = 'http://www.w3.org/2000/svg';
      const svgEl = (tag, attrs = {}) => {
        const node = document.createElementNS(ns, tag);
        for (const [ak, av] of Object.entries(attrs)) node.setAttribute(ak, String(av));
        return node;
      };
      const w = 640; const h = 190; const px = 38; const py = 20; const pw = w - px * 2; const ph = h - py - 28;
      const svg = svgEl('svg', { viewBox: `0 0 ${w} ${h}`, style: 'width:100%;max-width:720px;height:auto;display:block;' });
      const step = pw / 12;
      const linePts = [];
      months.forEach((m, i) => {
        const x = px + i * step + step * 0.2;
        const bw = step * 0.6;
        const bh = (Number(m.actual || 0) / maxVal) * ph;
        svg.append(svgEl('rect', { x: x.toFixed(1), y: (py + ph - bh).toFixed(1), width: bw.toFixed(1), height: Math.max(2, bh).toFixed(1), rx: 3, fill: '#2563eb' }));
        const tx = px + i * step + step * 0.5;
        const ty = py + ph - (Number(m.target || 0) / maxVal) * ph;
        linePts.push(`${tx.toFixed(1)},${ty.toFixed(1)}`);
        const lbl = svgEl('text', { x: tx.toFixed(1), y: h - 8, 'text-anchor': 'middle', 'font-size': 10, fill: '#64748b' });
        lbl.textContent = `${m.month}월`;
        svg.append(lbl);
      });
      if (linePts.length > 1) svg.append(svgEl('polyline', { points: linePts.join(' '), fill: 'none', stroke: '#ef4444', 'stroke-width': 2 }));
      kpiTrendBox.replaceChildren(card(`연간 추이 — ${k.label} (${year}) · 파랑=실적 / 빨강=목표`, svg, button('닫기', () => { kpiTrendBox.innerHTML = ''; })));
    };
    const kpiCard = card(`KPI 관리 (${kpiSum.period || '당월'})`, table(kpiSum.items || [], [
      ['label', '지표명'], ['actual', '실적'], ['target', '목표'], ['unit', '단위'], ['status', '신호등'], ['trend', '추세'],
    ], (k) => [
      ['연간 추이', () => showKpiTrend(k)],
      ...(isManager() ? [['목표 설정', () => ask(`KPI 목표 설정 — ${k.label}`, [
        { name: 'period', label: '기간 (YYYY-MM)', value: k.period || new Date().toISOString().slice(0, 7), required: true },
        { name: 'targetValue', label: `목표 값 (${k.unit})`, type: 'number', value: String(k.target ?? 0), required: true },
        { name: 'warnThresholdPct', label: '주의 임계치 (%)', type: 'number', value: '80' },
      ], (v) => api('/kpis/targets', {
        method: 'PUT',
        body: { kpiCode: k.kpiCode, period: v.period, targetValue: Number(v.targetValue), warnThresholdPct: Number(v.warnThresholdPct || 80) },
      }))]] : []),
    ]), ...(!isPartnerOnly() ? [button('KPI 리포트 ↗', () => {
      const p = kpiSum.period || new Date().toISOString().slice(0, 7);
      window.open(`./kpi-report.html?period=${encodeURIComponent(p)}`, 'axCrmKpiReport', 'width=1440,height=920,noopener=no');
    })] : []));
    const meetingCard = card('Sales Meeting 지원 (Deal Class A/B/C · Top 10 · Win/Loss)', el('div', { style: 'display:flex;flex-direction:column;gap:14px' },
      table(meeting.stages || [], [['stage', '단계'], ['count', '건수'], ['amountKrw', '금액(KRW)'], ['classA', 'Class A (≥1.4억)'], ['classB', 'Class B (≥1,400만)'], ['classC', 'Class C']], () => []),
      el('strong', { style: 'font-size:0.86rem' }, 'Top 10 오픈 Deal'),
      table(meeting.topDeals || [], [['dealClass', '등급'], ['name', '기회명'], ['stage', '단계'], ['expectedAmountKrw', 'KRW 금액'], ['probability', '확률(%)'], ['ownerName', '담당자']], () => []),
      el('strong', { style: 'font-size:0.86rem' }, 'Win/Loss 사유 분포'),
      table(meeting.winLoss || [], [['status', '결과'], ['code', '사유 코드'], ['count', '건수']], () => [])));
    const reportCard = card('영업 리포트 관리 (주간·월간·Win/Loss·Big Deal)', table(reportsPage.items || [], [
      ['reportType', '유형'], ['title', '제목'], ['periodFrom', '시작일'], ['periodTo', '종료일'], ['status', '상태'], ['publishedAt', '발행일'],
    ], (r) => [
      ...(r.status === 'DRAFT' ? [['편집', () => ask('영업 리포트 코멘트 보완', [
        { name: 'executiveSummary', label: '요약', value: r.executiveSummary || '' },
        { name: 'issuesAndBlockers', label: '이슈·장애물', value: r.issuesAndBlockers || '' },
        { name: 'actionPlan', label: '실행 계획', value: r.actionPlan || '' },
      ], (v) => api(`/reports/${r.id}`, { method: 'PATCH', version: r.version, body: v }))]] : []),
      ...(r.status === 'DRAFT' && isManager() ? [['발행', async () => { await api(`/reports/${r.id}/publish`, { method: 'POST', version: r.version }); await render(current); say('리포트 발행 완료'); }]] : []),
    ]), button('+ 리포트 생성', () => ask('영업 리포트 스냅샷 생성', [
      { name: 'reportType', label: '유형', options: ['WEEKLY_PIPELINE', 'MONTHLY_SALES', 'WIN_LOSS_ANALYSIS', 'BIG_DEAL_REVIEW'], value: 'WEEKLY_PIPELINE', required: true },
      { name: 'title', label: '제목', required: true },
      { name: 'periodFrom', label: '시작일', type: 'date', value: new Date(Date.now() - 7 * 86400000).toISOString().slice(0, 10), required: true },
      { name: 'periodTo', label: '종료일', type: 'date', value: new Date().toISOString().slice(0, 10), required: true },
      { name: 'executiveSummary', label: '요약 (선택)' },
      { name: 'actionPlan', label: '실행 계획 (선택)' },
    ], (v) => api('/reports', { method: 'POST', body: v }))), button('인쇄', () => window.print()));
    return el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, kpis, kpiCard, kpiTrendBox, meetingCard, reportCard, byPipelineSummary, pipelineSummary, ...(prm ? [card('PRM 지표', prm)] : []), proposals);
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
  if (!unitPrice || extra) throw new Error(`품목 ${i + 1}번째 줄: '품목ID, 수량, 단가' 형식으로 입력하세요 (품목코드 또는 품목 ID, 단가에 천 단위 쉼표 제외)`);
  // 품목코드로 적어도 품목 ID 로 바꿔 보낸다.
  const byCode = [...masters.product].find(([, label]) => label.split(' ')[0] === itemId)?.[0];
  return { itemId: byCode || itemId, quantity, unitPrice };
});
const quoteFields = (q = {}) => [
  { name: 'currency', label: '통화', value: q.currency || 'KRW', required: true },
  { name: 'lines', label: "품목 (한 줄에 '품목코드, 수량, 단가')", multiline: true, required: true, value: (q.lines || []).map((l) => `${l.itemId}, ${l.quantity}, ${l.unitPrice}`).join('\n') },
  { name: 'notes', label: '메모', multiline: true, value: q.notes || '' },
];
const quoteBody = ({ lines, ...v }) => ({ ...v, lines: parseLines(lines) });
// 서버 update_quote와 같은 수정 가능 조건: 초안·반려, 또는 승인 후 ERP 주문 반려.
const quoteEditable = (q) => ['DRAFT', 'REJECTED'].includes(q.status) || (q.status === 'APPROVED' && q.orderStatus === 'REJECTED');

const printQuote = (q, title) => {
  const dlg = $('#quote-print-dialog');
  const body = $('#quote-print-body');
  const subtotal = (q.lines || []).reduce((acc, l) => acc + Number(l.quantity || 0) * Number(l.unitPrice || 0), 0);
  const vat = subtotal * 0.1;
  const grand = subtotal + vat;
  const refNo = `QT-${String(q.updatedAt || new Date().toISOString()).slice(0, 7).replace('-', '')}-${String(q.id || '').slice(-6).toUpperCase()}`;
  const lineRows = (q.lines || []).map((l, i) => el('tr', {},
    el('td', {}, String(i + 1)), el('td', {}, fmt(l.itemId)), el('td', {}, fmt(l.quantity)), el('td', {}, fmt(l.unitPrice)),
    el('td', {}, (Number(l.quantity || 0) * Number(l.unitPrice || 0)).toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 }))));
  body.replaceChildren(el('div', { class: 'quote-sheet' },
    el('h3', {}, `견적서 (Quotation) · ${title || ''}`),
    el('p', {}, `견적번호: ${refNo} · 상태: ${fmt(q.status)} · 작성자: ${fmt(q.createdBy)}`),
    el('p', {}, `통화: ${fmt(q.currency)} · 환율: ${fmt(q.fxRate || '1')} (${fmt(q.fxRateDate || '-')}) · KRW 환산(공급가): ${fmt(q.totalAmountKrw || '-')}`),
    el('table', {}, el('thead', {}, el('tr', {}, ...['#', '품목 ID', '수량', '단가', '금액'].map((h) => el('th', {}, h)))), el('tbody', {}, ...lineRows)),
    el('p', { style: 'text-align:right;font-weight:700' },
      `공급가액: ${subtotal.toLocaleString(undefined, { minimumFractionDigits: 2 })} ${fmt(q.currency)} · VAT(10%): ${vat.toLocaleString(undefined, { minimumFractionDigits: 2 })} · 합계: ${grand.toLocaleString(undefined, { minimumFractionDigits: 2 })} ${fmt(q.currency)}`),
    el('p', {}, `비고: ${fmt(q.notes || '-')}`),
    el('p', { style: 'font-size:0.75rem;color:#64748b' }, '※ 본 견적서는 AX-CRM 초안/승인 문서이며 확정 가격·여신·세금·수주 원장은 ERP에서 관리됩니다.')));
  dlg.showModal();
};

let mdmSubTab = 'accounts';
let partnerSubTab = 'deals';
let quoteDealId = null; // 대화상자 처리 후 화면을 다시 그려도 열려 있던 견적 패널을 유지한다.
views.partner = { menu: '파트너', async draw() {
  const [deals, assignments, managed, pending, handoffs, handoffSummary, mdfPage, profilesPage, rebatesPage] = await Promise.all([api('/partner/deal-registrations?size=100'), api('/partner/lead-assignments'),
    isManager() ? api('/partner/lead-assignments/managed') : null, isManager() ? api('/partner/quotes?status=SUBMITTED') : null,
    isManager() ? api('/partner/handoffs?size=100') : null, isManager() ? api('/partner/handoffs/summary') : null,
    api('/partner/mdf-requests?size=100').catch(() => ({ items: [] })),
    api('/partner/profiles?size=100').catch(() => ({ items: [] })),
    api('/partner/rebates?size=100').catch(() => ({ items: [] }))]);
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
      ['인쇄', () => printQuote(q, deal.prospectName)],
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
  const assignmentList = card('내 Lead 배정', table(assignments.items || [], [['prospectName', '잠재 고객'], ['status', '상태'], ['acceptBy', '수락 기한'], ['acceptedAt', '수락 시각'], ['assignedBy', '배정자']], (r) => r.status !== 'ASSIGNED' ? [] : [
    ['수락', async () => { await api(`/partner/leads/${r.leadId}/assignments/${r.id}/accept`, { method: 'POST' }); await render(current); say('Lead 배정 수락 완료'); }],
    ['거절', () => ask('Lead 배정 거절', [{ name: 'reason', label: '거절 사유', required: true }], (v) => api(`/partner/leads/${r.leadId}/assignments/${r.id}/decline`, { method: 'POST', body: v }))],
  ]));
  const opened = deals.items.find((d) => d.id === quoteDealId && d.opportunityId);
  if (opened) await showQuotes(opened);
  // 매니저 배정 현황: Lead별 최신 배정이 만료·거절이면 바로 재배정할 수 있다.
  const latest = new Set();
  const managedList = managed && card('배정 현황 (매니저)', table(managed.items || [], [['prospectName', '잠재 고객'], ['assignedTo', '파트너'], ['status', '상태'], ['acceptBy', '수락 기한'], ['acceptedAt', '수락 시각'], ['declineReason', '거절 사유'], ['leadOwnerId', 'Lead 담당']], (r) => {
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
  const mdfList = card('파트너 MDF 신청·집행 증적', table(mdfPage?.items || [], [
    ['title', '캠페인명'], ['campaignType', '유형'], ['requestedAmount', '신청액'], ['currency', '통화'], ['requestedAmountKrw', 'KRW 환산'], ['actualSpendAmount', '집행액'], ['status', '상태'], ['plannedStartDate', '시작'], ['plannedEndDate', '종료'],
  ], (m) => [
    ...(m.status === 'DRAFT' || m.status === 'REJECTED' ? [['제출', async () => { await api(`/partner/mdf-requests/${m.id}/submit`, { method: 'POST', version: m.version }); await render(current); say('MDF 제출 완료'); }]] : []),
    ...(m.status === 'SUBMITTED' && isManager() ? [
      ['승인', () => ask('MDF 승인', [{ name: 'note', label: '메모' }], (v) => api(`/partner/mdf-requests/${m.id}/review`, { method: 'POST', version: m.version, body: { decision: 'APPROVE', ...v } }))],
      ['반려', () => ask('MDF 반려', [{ name: 'note', label: '사유', required: true }], (v) => api(`/partner/mdf-requests/${m.id}/review`, { method: 'POST', version: m.version, body: { decision: 'REJECT', ...v } }))],
    ] : []),
    ...(m.status === 'APPROVED' ? [['증적 제출', () => ask('MDF 집행 증적 제출', [
      { name: 'actualSpendAmount', label: '실집행액', required: true },
      { name: 'evidenceNote', label: '증적 내용', multiline: true, required: true },
    ], (v) => api(`/partner/mdf-requests/${m.id}/claim`, { method: 'POST', version: m.version, body: v }))]] : []),
    ...(m.status === 'CLAIM_SUBMITTED' && isManager() ? [['종결', async () => { await api(`/partner/mdf-requests/${m.id}/close`, { method: 'POST', version: m.version }); await render(current); say('MDF 종결 완료'); }]] : []),
  ]), button('+ MDF 신청', () => ask('MDF 신청 등록', [
    { name: 'title', label: '캠페인명', required: true },
    { name: 'campaignType', label: '유형', options: ['EXHIBITION', 'SEMINAR', 'DIGITAL', 'CO_MARKETING', 'OTHER'], value: 'EXHIBITION', required: true },
    { name: 'currency', label: '통화', value: 'KRW', required: true },
    { name: 'requestedAmount', label: '신청 금액', required: true },
    { name: 'plannedStartDate', label: '시작일', type: 'date', required: true },
    { name: 'plannedEndDate', label: '종료일', type: 'date', required: true },
    { name: 'salesOrgCode', label: '영업 조직 코드' },
    { name: 'businessUnitCode', label: '사업부 코드' },
    { name: 'description', label: '상세 계획', multiline: true, required: true },
  ], (v) => fxHint(api('/partner/mdf-requests', { method: 'POST', body: v })))));
  const profileCard = card('파트너 등급·연간 목표', table(profilesPage?.items || [], [
    ['partnerUserId', '파트너 ID'], ['tier', '등급'], ['regionCode', '지역'], ['fiscalYear', '회계연도'], ['annualQuotaKrw', '연간 목표(KRW)'], ['status', '상태'],
  ], () => []), ...(isManager() ? [button('+ 파트너 등급/목표', () => ask('파트너 등급·목표 등록', [
    { name: 'partnerUserId', label: '파트너 사용자 ID', required: true },
    { name: 'tier', label: '등급', options: ['BRONZE', 'SILVER', 'GOLD', 'PLATINUM'], value: 'GOLD', required: true },
    { name: 'fiscalYear', label: '회계연도', type: 'number', value: String(new Date().getFullYear()), required: true },
    { name: 'annualQuotaKrw', label: '연간 목표 금액(KRW)', required: true },
    { name: 'regionCode', label: '지역 코드' },
  ], (v) => api('/partner/profiles', { method: 'PUT', body: v })))] : []));
  const rebateCard = card('리베이트 결과 (ERP 읽기 전용 Projection)', table(rebatesPage?.items || [], [
    ['partnerUserId', '파트너 ID'], ['period', '기간'], ['qualifyingSalesAmount', '인정 매출'], ['rebateRatePct', '리베이트율(%)'], ['rebateAmount', '리베이트 금액'], ['currency', '통화'], ['erpVoucherNo', 'ERP 전표'], ['payoutStatus', '지급 상태'],
  ], () => []));
  const subTabs = [
    ['deals', 'Deal 등록·심사', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, dealList, quotes)],
    ['assignments', 'Lead 배정·현황', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, assignmentList, ...(managedList ? [managedList] : []))],
    ['support', '견적·지원(MDF)', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, ...(pendingList ? [pendingList] : []), mdfList)],
    ['eval', '등급·목표·리베이트·연계', el('div', { style: 'display:flex;flex-direction:column;gap:18px' }, profileCard, rebateCard, ...(handoffMetrics ? [handoffMetrics] : []), ...(handoffList ? [handoffList] : []))],
  ];
  const activeKey = subTabs.some(([k]) => k === partnerSubTab) ? partnerSubTab : 'deals';
  const switcher = el('div', { class: 'dash-tabs', role: 'tablist', 'aria-label': '파트너 PRM 메뉴' },
    ...subTabs.map(([k, label]) => el('button', {
      type: 'button',
      class: `dash-tab-btn${k === activeKey ? ' active' : ''}`,
      onclick: () => { partnerSubTab = k; render(current); },
    }, label)));
  const activeBody = subTabs.find(([k]) => k === activeKey)[2];
  return el('div', { style: 'display:flex;flex-direction:column;gap:16px' }, switcher, activeBody);
} };

// ---------- 알림 (STD-UI-09 훅) ----------
async function refreshNotifications() {
  // 목록별로 따로 불러와 권한 없는 목록(403)이 있어도 나머지 알림은 보여준다.
  const load = (allowed, path) => (allowed ? api(path) : Promise.reject(new Error('skip')));
  const prmUser = hasRole('crm:partner-sales', 'crm:sales-representative', 'crm:sales-manager', 'crm:admin');
  const [requests, claims, assignments, deals, pendingQuotes, decidedQuotes] = (await Promise.allSettled([
    api('/service-requests?size=100').then((r) => r.items), api('/customer-claims?status=RESPONSE_READY&size=100').then((r) => r.items),
    load(prmUser, '/partner/lead-assignments').then((r) => r.items), load(isManager(), '/partner/deal-registrations?size=100'),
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
  try { await loadMasters(); pane.replaceChildren(await views[tab].draw()); } catch (err) { pane.replaceChildren(); say(err.message, true); }
}

async function show(tab, push = true) {
  if (tab === 'rates') { tab = 'contacts'; mdmSubTab = 'rates'; }
  if (!Object.hasOwn(views, tab)) tab = 'dashboard';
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
// 가이드는 새 창의 전체 화면으로 연다. 가이드에서 업무 화면으로 돌아올 수 있게 이 창에 이름을 붙인다.
window.name = 'ax-crm-main';
$('#guide-open').addEventListener('click', () => window.open('./guide.html#playbook', 'ax-crm-guide')?.focus());
$('#login').addEventListener('click', () => login().catch((e) => { $('#gate-error').textContent = e.message; }));
$('#quote-print-close')?.addEventListener('click', () => $('#quote-print-dialog').close());
$('#quote-print-btn')?.addEventListener('click', () => window.print());
$('#lang-select')?.addEventListener('change', (e) => { setLang(e.target.value); applyStaticI18n(); render(current); });
applyStaticI18n();

try {
  const user = await start();
  if (user) {
    $('#app').hidden = false;
    $('#guide-open').hidden = false;
    // 파트너 전용 사용자는 대시보드(PRM)와 파트너(PRM) 메뉴만 노출한다.
    if (isPartnerOnly()) {
      document.querySelectorAll('[data-tab]').forEach((b) => {
        if (!['dashboard', 'partner'].includes(b.dataset.tab)) b.hidden = true;
      });
    }
    await show(location.hash.slice(1) || 'dashboard', false);
    refreshNotifications();
    setInterval(refreshNotifications, 60_000);
  } else {
    $('#gate').hidden = false;
    await login(); // SSO 세션이 없으면 로그인 화면으로 바로 이동한다
  }
} catch (err) {
  $('#gate').hidden = false;
  $('#gate-error').textContent = err.message;
}
