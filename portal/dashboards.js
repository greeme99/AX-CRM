// AX-CRM / PRM 통합 대시보드 렌더러: 외부 차트 라이브러리 없이 인라인 SVG로 퍼널·도넛·막대·추이·게이지·분절 바를 그린다.
const SVG_NS = 'http://www.w3.org/2000/svg';
const PALETTE = ['#3b82f6', '#10b981', '#f59e0b', '#8b5cf6', '#06b6d4', '#94a3b8'];

function svgEl(tag, attrs = {}, text) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  if (text !== undefined) node.textContent = text;
  return node;
}

const num = (v) => Number(v || 0);
const isUuid = (v) => /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(String(v || ''));
const userDisplay = (id, fallbackName) => {
  if (fallbackName && String(fallbackName).trim()) return String(fallbackName).trim();
  const s = String(id || '').trim();
  if (!s) return '-';
  const u = window.AX_USER;
  if (u && (s === u.sub || s === u.id || s === u.actorId)) {
    return u.name || u.preferred_username || u.email || s;
  }
  return isUuid(s) ? `담당자 (${s.slice(0, 6)})` : s;
};
const wonFmt = (v) => {
  const n = num(v);
  if (n >= 100_000_000) return `${(n / 100_000_000).toFixed(1)}억`;
  if (n >= 10_000) return `${Math.round(n / 10_000).toLocaleString()}만`;
  return n.toLocaleString();
};

/** 5-step Lead Lifecycle strip (Image 1) */
function lifecycleStrip(el) {
  const steps = [
    ['1. 수집', 'Capture'],
    ['2. 검증', 'Qualify'],
    ['3. 육성', 'Nurture'],
    ['4. 전환', 'Convert'],
    ['5. 유지', 'Retain'],
  ];
  return el('div', { class: 'dash-lifecycle' }, ...steps.flatMap(([ko, en], i) => [
    el('div', { class: `dash-step s${i}` }, el('strong', {}, `${ko} (${en})`)),
    ...(i < steps.length - 1 ? [el('span', { class: 'dash-arrow' }, '→')] : []),
  ]));
}

/** Trapezoid Funnel SVG (Images 1, 2, 3, 4) */
function svgFunnel(items, el) {
  const rows = items.length ? items : [{ label: '데이터 없음', count: 0 }];
  const max = Math.max(1, ...rows.map((r) => num(r.count)));
  const svg = svgEl('svg', { viewBox: '0 0 360 220', class: 'dash-svg' });
  const h = 190 / rows.length;
  rows.forEach((r, i) => {
    const c = num(r.count);
    const wTop = i === 0 ? 200 : Math.max(54, (num(rows[i - 1].count) / max) * 200);
    const wBot = Math.max(44, (c / max) * 200);
    const y = 14 + i * h;
    const x1 = 110 - wTop / 2;
    const x2 = 110 + wTop / 2;
    const x3 = 110 + wBot / 2;
    const x4 = 110 - wBot / 2;
    svg.append(svgEl('polygon', {
      points: `${x1},${y} ${x2},${y} ${x3},${y + h - 4} ${x4},${y + h - 4}`,
      fill: PALETTE[i % PALETTE.length],
      opacity: '0.9',
      rx: '4',
    }));
    svg.append(svgEl('text', {
      x: 110, y: y + (h - 4) / 2 + 4, 'text-anchor': 'middle',
      fill: '#fff', 'font-size': '11', 'font-weight': '700',
    }, String(c)));
    svg.append(svgEl('text', {
      x: 224, y: y + (h - 4) / 2 + 4, fill: 'var(--text-main)',
      'font-size': '11.5', 'font-weight': '600',
    }, `${r.label || r.stage} (${c})`));
  });
  return el('div', { class: 'dash-chart-box' }, svg);
}

/** Donut Chart SVG with legend (Images 1, 3) */
function svgDonut(items, centerTitle, el) {
  const rows = items.length ? items : [{ label: '데이터 없음', count: 1 }];
  const total = rows.reduce((s, r) => s + num(r.count), 0) || 1;
  const r = 52;
  const circ = 2 * Math.PI * r;
  const svg = svgEl('svg', { viewBox: '0 0 150 150', class: 'dash-donut-svg' });
  let offset = 0;
  rows.forEach((item, i) => {
    const frac = num(item.count) / total;
    const dash = Math.max(0, frac * circ);
    svg.append(svgEl('circle', {
      cx: 75, cy: 75, r, fill: 'none', stroke: PALETTE[i % PALETTE.length],
      'stroke-width': 20, 'stroke-dasharray': `${dash} ${circ - dash}`,
      'stroke-dashoffset': -offset, transform: 'rotate(-90 75 75)',
    }));
    offset += dash;
  });
  svg.append(svgEl('text', { x: 75, y: 72, 'text-anchor': 'middle', 'font-size': '18', 'font-weight': '800', fill: 'var(--text-main)' }, String(items.reduce((s, x) => s + num(x.count), 0))));
  svg.append(svgEl('text', { x: 75, y: 90, 'text-anchor': 'middle', 'font-size': '10', fill: 'var(--text-sub)' }, centerTitle));
  const legend = el('ul', { class: 'dash-legend' }, ...items.map((it, i) => el('li', {},
    el('span', { class: 'dash-dot', style: `background:${PALETTE[i % PALETTE.length]}` }),
    el('span', {}, `${it.label}`),
    el('strong', {}, `${Math.round((num(it.count) / total) * 100)}% (${it.count})`))));
  return el('div', { class: 'dash-donut-wrap' }, svg, legend);
}

/** Vertical Bars SVG (Images 3, 5) */
function svgBars(items, el) {
  const rows = items.length ? items : [{ stage: '-', count: 0 }];
  const max = Math.max(1, ...rows.map((r) => num(r.count)));
  const svg = svgEl('svg', { viewBox: '0 0 360 190', class: 'dash-svg' });
  const slot = 320 / rows.length;
  rows.forEach((r, i) => {
    const bw = Math.min(44, slot * 0.62);
    const bh = (num(r.count) / max) * 124;
    const x = 20 + i * slot + (slot - bw) / 2;
    const y = 148 - bh;
    svg.append(svgEl('rect', { x, y, width: bw, height: Math.max(3, bh), rx: 6, fill: PALETTE[i % PALETTE.length] }));
    svg.append(svgEl('text', { x: x + bw / 2, y: y - 5, 'text-anchor': 'middle', 'font-size': '11', 'font-weight': '700', fill: 'var(--text-main)' }, String(r.count)));
    svg.append(svgEl('text', { x: x + bw / 2, y: 168, 'text-anchor': 'middle', 'font-size': '9.5', fill: 'var(--text-sub)' }, String(r.stage || r.label || '').slice(0, 8)));
  });
  return el('div', { class: 'dash-chart-box' }, svg);
}

/** Area Line Trend SVG (Images 2, 3, 4) */
function svgAreaLine(points, el) {
  const rows = points.length ? points : [{ label: '-', forecastQty: 0, actualQty: 0 }];
  const max = Math.max(1, ...rows.map((r) => Math.max(num(r.forecastQty), num(r.actualQty))));
  const svg = svgEl('svg', { viewBox: '0 0 380 190', class: 'dash-svg' });
  const step = rows.length > 1 ? 320 / (rows.length - 1) : 0;
  const pt = (i, v) => [30 + (rows.length > 1 ? i * step : 160), 148 - (num(v) / max) * 120];
  const fPts = rows.map((r, i) => pt(i, r.forecastQty));
  const aPts = rows.map((r, i) => pt(i, r.actualQty));
  const areaD = `M ${fPts[0][0]} 148 ` + fPts.map(([x, y]) => `L ${x} ${y}`).join(' ') + ` L ${fPts[fPts.length - 1][0]} 148 Z`;
  svg.append(svgEl('path', { d: areaD, fill: '#3b82f6', opacity: '0.16' }));
  svg.append(svgEl('polyline', { points: fPts.map((p) => p.join(',')).join(' '), fill: 'none', stroke: '#3b82f6', 'stroke-width': 2.5 }));
  svg.append(svgEl('polyline', { points: aPts.map((p) => p.join(',')).join(' '), fill: 'none', stroke: '#10b981', 'stroke-width': 2.2, 'stroke-dasharray': '5 3' }));
  fPts.forEach(([x, y], i) => {
    svg.append(svgEl('circle', { cx: x, cy: y, r: 4, fill: '#3b82f6' }));
    svg.append(svgEl('text', { x, y: 168, 'text-anchor': 'middle', 'font-size': '9.5', fill: 'var(--text-sub)' }, rows[i].label));
  });
  return el('div', { class: 'dash-chart-box' }, svg,
    el('div', { class: 'dash-inline-legend' },
      el('span', {}, el('i', { class: 'dash-dot', style: 'background:#3b82f6' }), '전망 수량'),
      el('span', {}, el('i', { class: 'dash-dot', style: 'background:#10b981' }), '수주 실적')));
}

/** Semi-circle Gauge SVG (Image 5) */
function svgGauge(pct, label, el) {
  const clamped = Math.max(0, Math.min(100, num(pct)));
  const r = 64;
  const half = Math.PI * r;
  const filled = (clamped / 100) * half;
  const svg = svgEl('svg', { viewBox: '0 0 180 112', class: 'dash-gauge-svg' });
  svg.append(svgEl('path', { d: 'M 26 94 A 64 64 0 0 1 154 94', fill: 'none', stroke: 'var(--border-color)', 'stroke-width': 16, 'stroke-linecap': 'round' }));
  svg.append(svgEl('path', { d: 'M 26 94 A 64 64 0 0 1 154 94', fill: 'none', stroke: '#f97316', 'stroke-width': 16, 'stroke-linecap': 'round', 'stroke-dasharray': `${filled} ${half}` }));
  svg.append(svgEl('text', { x: 90, y: 78, 'text-anchor': 'middle', 'font-size': '24', 'font-weight': '800', fill: 'var(--text-main)' }, `${clamped.toFixed(1)}%`));
  svg.append(svgEl('text', { x: 90, y: 98, 'text-anchor': 'middle', 'font-size': '10.5', fill: 'var(--text-sub)' }, label));
  return el('div', { class: 'dash-gauge-wrap' }, svg);
}

/** Segmented Progress Bar (Image 5) */
function segmentedBar(pct, el) {
  const total = 20;
  const on = Math.round((Math.max(0, Math.min(100, num(pct))) / 100) * total);
  return el('div', { class: 'dash-seg' }, ...Array.from({ length: total }, (_, i) => el('span', { class: i < on ? 'on' : '' })));
}

function kpiCard(title, value, sub, tone, el) {
  return el('div', { class: `dash-kpi ${tone}` },
    el('span', { class: 'dash-kpi-label' }, title),
    el('strong', { class: 'dash-kpi-val' }, value),
    el('small', { class: 'dash-kpi-sub' }, sub));
}

let crmTopN = 5;

export async function drawCrmDashboard(api, { el, card, pill, fmt }) {
  const [d, taskRes] = await Promise.all([
    api(`/dashboards/crm-overview?topN=${crmTopN}`),
    api('/my-tasks').catch(() => ({ items: [] })),
  ]);
  const k = d.kpis || {};
  const kpis = el('div', { class: 'dash-kpi-grid' },
    kpiCard('총 리드 (Total Leads)', String(k.totalLeads ?? 0), `신규 ${k.newLeads ?? 0} · 적격 ${k.qualifiedLeads ?? 0}`, 'blue', el),
    kpiCard('진행 중 기회 (Open Deals)', String(k.openOpportunities ?? 0), `파이프라인 ₩${wonFmt(k.openPipelineAmount)}`, 'teal', el),
    kpiCard('수주 성공률 (Win Rate)', `${k.winRate ?? 0}%`, `수주 ${k.wonOpportunities ?? 0}건 · ₩${wonFmt(k.wonAmount)}`, 'purple', el),
    kpiCard('리드 전환율 (Conversion)', `${k.leadConversionRate ?? 0}%`, `담당자 ${k.totalContacts ?? 0} · 활동 ${k.activityCount ?? 0}`, 'amber', el));

  const row1 = el('div', { class: 'dash-grid-2' },
    card('Lead / Pipeline 퍼널', svgFunnel(d.leadFunnel || [], el)),
    card('Opportunity 단계별 건수', svgBars(d.pipelineStages || [], el)));

  const row2 = el('div', { class: 'dash-grid-2' },
    card('월별 물량 전망 vs 수주 실적', svgAreaLine(d.forecastTrend || [], el)),
    card('Lead 유입 소스 분포', svgDonut(d.leadSources || [], 'Total Leads', el)));

  const maxTeam = Math.max(1, ...(d.teamPerformance || []).map((t) => num(t.amount)));
  const teamBody = (d.teamPerformance || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['담당자', '기회 수', '수주', '예상 금액(KRW)', '수주율', '성과 바'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...(d.teamPerformance || []).map((t) => el('tr', {},
        el('td', { title: t.ownerId || '' }, userDisplay(t.ownerId, t.ownerName)), el('td', {}, String(t.deals)), el('td', {}, String(t.wonDeals)),
        el('td', {}, `₩${wonFmt(t.amount)}`), el('td', {}, `${t.winRate}%`),
        el('td', {}, segmentedBar((num(t.amount) / maxTeam) * 100, el)))))))
    : el('p', { class: 'status-line' }, '집계할 기회 데이터가 없습니다');

  const gaugeAndTeam = el('div', { class: 'dash-grid-1-2' },
    card('수주 성공 게이지', svgGauge(k.winRate ?? 0, 'Win Rate', el)),
    card('팀 영업 성과 (Team Performance)', teamBody));

  const recentLeads = card('최근 Lead', (d.recentLeads || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['잠재 고객', '소스', '상태', '담당'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...d.recentLeads.map((r) => el('tr', {}, el('td', {}, r.prospectName), el('td', {}, r.source || '-'), el('td', {}, pill(r.status)), el('td', { title: r.ownerId || '' }, userDisplay(r.ownerId, r.ownerName || r.contactName)))))))
    : el('p', { class: 'status-line' }, '최근 Lead가 없습니다'));

  const recentOpps = card('최근 Opportunity', (d.recentOpportunities || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['기회명', '단계', '금액', '확률'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...d.recentOpportunities.map((r) => el('tr', {}, el('td', {}, r.name), el('td', {}, pill(r.stage)), el('td', {}, `${wonFmt(r.expectedAmountKrw || r.expectedAmount)}`), el('td', {}, `${r.probability}%`))))))
    : el('p', { class: 'status-line' }, '최근 Opportunity가 없습니다'));

  const actFeed = card('최근 영업 활동 (Activity Feed)', (d.recentActivities || []).length
    ? el('ul', { class: 'timeline' }, ...d.recentActivities.map((a) => {
      const target = [a.customerName, a.contactName, a.opportunityName].filter(Boolean).join(' · ');
      const actorName = userDisplay(a.createdBy, a.createdByName);
      const label = [fmt(a.occurredAt), `[${a.channel}]`, a.subject, target, actorName].filter(Boolean).join(' · ');
      return el('li', { title: a.createdBy || '' }, label);
    }))
    : el('p', { class: 'status-line' }, '최근 활동 기록이 없습니다'));

  const topBox = el('div', { class: 'dash-grid-2' });
  const makeTopSel = (onChange) => {
    const sel = el('select', { class: 'input-text', style: 'width:auto;padding:4px 8px;font-size:0.8rem;' },
      ...[5, 10, 20].map((n) => el('option', { value: String(n) }, `Top ${n}`)));
    sel.value = String(crmTopN);
    sel.addEventListener('change', () => onChange(Number(sel.value)));
    return sel;
  };
  const renderTop = (data) => {
    const changeTopN = async (n) => {
      crmTopN = n;
      const next = await api(`/dashboards/crm-overview?topN=${crmTopN}`);
      renderTop(next);
    };
    const topLeadsCard = card(`Top ${crmTopN} Lead`, (data.topLeads || []).length
      ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
        el('thead', {}, el('tr', {}, ...['잠재 고객', '소스', '상태', '담당'].map((h) => el('th', {}, h)))),
        el('tbody', {}, ...data.topLeads.map((r) => el('tr', {}, el('td', {}, r.prospectName), el('td', {}, r.source || '-'), el('td', {}, pill(r.status)), el('td', { title: r.ownerId || '' }, userDisplay(r.ownerId, r.ownerName || r.contactName)))))))
      : el('p', { class: 'status-line' }, '진행 중 Lead가 없습니다'), makeTopSel(changeTopN));

    const topOppsCard = card(`Top ${crmTopN} Opportunity`, (data.topOpportunities || []).length
      ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
        el('thead', {}, el('tr', {}, ...['기회명', '단계', '금액(KRW)', '확률'].map((h) => el('th', {}, h)))),
        el('tbody', {}, ...data.topOpportunities.map((r) => el('tr', {}, el('td', {}, r.name), el('td', {}, pill(r.stage)), el('td', {}, `₩${wonFmt(r.expectedAmountKrw || r.expectedAmount)}`), el('td', {}, `${r.probability}%`))))))
      : el('p', { class: 'status-line' }, '진행 중 Opportunity가 없습니다'), makeTopSel(changeTopN));

    topBox.replaceChildren(topLeadsCard, topOppsCard);
  };
  renderTop(d);

  const myTasksCard = card('My Task (미완료 체크리스트)', (taskRes.items || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['기회명', '단계', '활동 항목', '구분'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...taskRes.items.map((t) => el('tr', {},
        el('td', {}, t.opportunityName || '-'),
        el('td', {}, pill(t.stage)),
        el('td', {}, t.title),
        el('td', {}, t.isExitRequired ? pill('Exit') : pill('Key')))))))
    : el('p', { class: 'status-line' }, '할당된 미완료 Activity가 없습니다'));

  return el('div', { class: 'dash-root' },
    lifecycleStrip(el), kpis, row1, row2, gaugeAndTeam,
    el('div', { class: 'dash-grid-2' }, recentLeads, recentOpps),
    topBox,
    el('div', { class: 'dash-grid-2' }, myTasksCard, actFeed));
}

export async function drawPrmDashboard(api, { el, card, pill }) {
  const d = await api('/dashboards/prm-overview');
  const k = d.kpis || {};
  const mdf = d.mdf?.summary || {};

  const kpis = el('div', { class: 'dash-kpi-grid' },
    kpiCard('총 Deal 등록', String(k.totalDeals ?? 0), `심사 대기 ${k.submittedDeals ?? 0} · 충돌 ${k.conflictDeals ?? 0}`, 'blue', el),
    kpiCard('Deal 승인율', `${k.approvalRate ?? 0}%`, `승인 ${k.approvedDeals ?? 0} · 반려 ${k.rejectedDeals ?? 0}`, 'teal', el),
    kpiCard('Deal 전환율', `${k.conversionRate ?? 0}%`, `Opportunity 전환 ${k.convertedDeals ?? 0}건`, 'purple', el),
    kpiCard('MDF 신청 총액', `₩${wonFmt(mdf.requestedKrw)}`, `승인 ₩${wonFmt(mdf.approvedKrw)} · ${mdf.totalCount ?? 0}건`, 'amber', el));

  const row1 = el('div', { class: 'dash-grid-2' },
    card('PRM Deal Registration 퍼널', svgFunnel(d.dealFunnel || [], el)),
    card('Deal 전환 게이지', svgGauge(k.conversionRate ?? 0, 'Conversion Rate', el)));

  const row2 = el('div', { class: 'dash-grid-3' },
    card('Lead 배정 상태 분포', svgDonut(d.assignments || [], 'Assignments', el)),
    card('파트너 견적 상태 분포', svgDonut(d.quotes || [], 'Quotes', el)),
    card('MDF 진행 현황', svgDonut(d.mdf?.byStatus || [], 'MDF', el)));

  const maxQuota = Math.max(1, ...(d.partnerBoard || []).map((p) => num(p.quotaKrw)));
  const boardBody = (d.partnerBoard || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['파트너', '등급', '지역', '연간 목표', 'Deal / 전환', '목표 규모 바'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...d.partnerBoard.map((p) => el('tr', {},
        el('td', { title: p.partnerUserId || '' }, userDisplay(p.partnerUserId, p.partnerName)), el('td', {}, pill(p.tier)), el('td', {}, p.regionCode || '-'),
        el('td', {}, `₩${wonFmt(p.quotaKrw)}`), el('td', {}, `${p.dealCount} / ${p.convertedCount}`),
        el('td', {}, segmentedBar((num(p.quotaKrw) / maxQuota) * 100, el)))))))
    : el('p', { class: 'status-line' }, '등록된 파트너 등급/목표가 없습니다');

  const recentDeals = card('최근 Deal 등록', (d.recentDeals || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['고객명', '등록자', '상태', '금액', '보호 기한'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...d.recentDeals.map((r) => el('tr', {},
        el('td', {}, r.prospectName), el('td', { title: r.submittedBy || '' }, userDisplay(r.submittedBy, r.submittedByName)), el('td', {}, pill(r.status)),
        el('td', {}, `${wonFmt(r.expectedAmount)} ${r.currency}`), el('td', {}, r.protectionUntil || '-'))))))
    : el('p', { class: 'status-line' }, '최근 Deal이 없습니다'));

  const recentRebates = card('리베이트 결과 (ERP 읽기 전용)', (d.recentRebates || []).length
    ? el('div', { class: 'ep-table-wrap' }, el('table', { class: 'ep-table' },
      el('thead', {}, el('tr', {}, ...['파트너', '기간', '리베이트율', '금액', '상태'].map((h) => el('th', {}, h)))),
      el('tbody', {}, ...d.recentRebates.map((r) => el('tr', {},
        el('td', {}, r.partnerUserId), el('td', {}, r.period), el('td', {}, `${r.rebateRatePct}%`),
        el('td', {}, `${wonFmt(r.rebateAmount)} ${r.currency}`), el('td', {}, pill(r.payoutStatus)))))))
    : el('p', { class: 'status-line' }, '리베이트 Projection 데이터가 없습니다'));

  return el('div', { class: 'dash-root' },
    kpis, row1, row2,
    card('파트너 등급 · 연간 목표 (Partner Leaderboard)', boardBody),
    el('div', { class: 'dash-grid-2' }, recentDeals, recentRebates));
}

let activeDashMode = null;

/** 단일 대시보드 화면 안에서 CRM / PRM 서브 탭을 전환한다. */
export async function drawCombinedDashboard(api, helpers, defaultMode = 'crm', { showKpiReport = true } = {}) {
  const { el } = helpers;
  if (!activeDashMode) activeDashMode = defaultMode;
  const content = el('div', { class: 'dash-root' });
  const crmBtn = el('button', { type: 'button', class: `dash-tab-btn${activeDashMode === 'crm' ? ' active' : ''}` }, 'CRM 대시보드');
  const prmBtn = el('button', { type: 'button', class: `dash-tab-btn${activeDashMode === 'prm' ? ' active' : ''}` }, 'PRM 대시보드');

  const load = async (mode) => {
    activeDashMode = mode;
    crmBtn.classList.toggle('active', mode === 'crm');
    prmBtn.classList.toggle('active', mode === 'prm');
    content.replaceChildren(el('p', { class: 'status-line' }, '로딩 중...'));
    const view = mode === 'prm' ? await drawPrmDashboard(api, helpers) : await drawCrmDashboard(api, helpers);
    content.replaceChildren(view);
  };

  crmBtn.addEventListener('click', () => load('crm'));
  prmBtn.addEventListener('click', () => load('prm'));

  const switcher = el('div', { class: 'dash-tabs', role: 'tablist', 'aria-label': '대시보드 구분' }, crmBtn, prmBtn);
  const kpiBtn = showKpiReport ? el('button', {
    type: 'button',
    class: 'btn btn-primary',
    onclick: () => {
      const p = new Date().toISOString().slice(0, 7);
      window.open(`./kpi-report.html?period=${encodeURIComponent(p)}`, 'axCrmKpiReport', 'width=1440,height=920,noopener=no');
    },
  }, 'KPI 리포트 ↗') : null;
  const topBar = el('div', { style: 'display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;' }, switcher, ...(kpiBtn ? [kpiBtn] : []));
  await load(activeDashMode);
  return el('div', { class: 'dash-root' }, topBar, content);
}
