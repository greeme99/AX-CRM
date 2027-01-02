// AX-CRM 전용 KPI 리포트 렌더링 모듈: 실데이터 기반 2페이지 인쇄 리포트·레이더 차트·새 창 복귀를 담당한다.
import { api, login, start } from './crm-sso.js';

const $ = (s) => document.querySelector(s);
const NS = 'http://www.w3.org/2000/svg';
const svgEl = (tag, attrs = {}) => {
  const n = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
  return n;
};
const el = (tag, attrs = {}, ...children) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === 'class') n.className = v;
    else if (k.startsWith('on') && typeof v === 'function') n.addEventListener(k.slice(2), v);
    else if (v !== undefined && v !== null && v !== false) n.setAttribute(k, String(v));
  }
  for (const c of children) {
    if (c === null || c === undefined || c === false) continue;
    n.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return n;
};

const num = (v) => Number(v || 0) || 0;
const won = (v) => {
  const n = num(v);
  if (n >= 1e8) return `${(n / 1e8).toFixed(1)}억`;
  if (n >= 1e4) return `${Math.round(n / 1e4).toLocaleString('ko-KR')}만`;
  return Math.round(n).toLocaleString('ko-KR');
};
const pct = (v) => `${Math.round(num(v) * 10) / 10}%`;
const fmtVal = (val, unit) => (unit === '원' ? `₩${won(val)}` : unit === '%' ? pct(val) : `${Number(val || 0).toLocaleString('ko-KR')}${unit || ''}`);
const sigColor = (s) => (s === 'GREEN' ? '#10b981' : s === 'YELLOW' ? '#f59e0b' : '#ef4444');
const arrowInfo = (actual, target, lowerIsBetter = false) => {
  const a = num(actual); const t = num(target);
  if (t <= 0) return { text: '-', cls: 'delta-flat' };
  const diff = ((a - t) / t) * 100;
  const good = lowerIsBetter ? a <= t : a >= t;
  const arrow = diff > 0.05 ? '▲' : diff < -0.05 ? '▼' : '—';
  return { text: `${arrow} ${diff >= 0 ? '+' : ''}${diff.toFixed(1)}%`, cls: good ? 'delta-up' : 'delta-down' };
};

function sparkline(values, color = '#2563eb') {
  const w = 86; const h = 28;
  const arr = (values || []).map(num);
  const max = Math.max(1, ...arr);
  const svg = svgEl('svg', { viewBox: `0 0 ${w} ${h}`, width: w, height: h });
  if (arr.length < 2) return svg;
  const pts = arr.map((v, i) => `${((i / (arr.length - 1)) * (w - 4) + 2).toFixed(1)},${(h - 3 - (v / max) * (h - 6)).toFixed(1)}`);
  svg.append(svgEl('polyline', { points: pts.join(' '), fill: 'none', stroke: color, 'stroke-width': 2, 'stroke-linecap': 'round' }));
  return svg;
}

function miniDonut(value, color = '#2563eb') {
  const v = Math.max(0, Math.min(100, num(value)));
  const r = 28; const c = 2 * Math.PI * r;
  const svg = svgEl('svg', { viewBox: '0 0 74 74', width: 72, height: 72 });
  svg.append(svgEl('circle', { cx: 37, cy: 37, r, fill: 'none', stroke: '#e2e8f0', 'stroke-width': 9 }));
  svg.append(svgEl('circle', {
    cx: 37, cy: 37, r, fill: 'none', stroke: color, 'stroke-width': 9,
    'stroke-dasharray': `${((v / 100) * c).toFixed(1)} ${c.toFixed(1)}`,
    'stroke-linecap': 'round', transform: 'rotate(-90 37 37)',
  }));
  const t = svgEl('text', { x: 37, y: 41, 'text-anchor': 'middle', 'font-size': 13, 'font-weight': 800, fill: '#0f172a' });
  t.textContent = `${Math.round(v)}%`;
  svg.append(t);
  return svg;
}

function needleGauge(value, maxVal = 100, color = '#10b981', label = '') {
  const ratio = Math.max(0, Math.min(1, num(value) / Math.max(1, num(maxVal))));
  const ang = Math.PI + ratio * Math.PI;
  const cx = 60; const cy = 58; const r = 42;
  const nx = cx + (r - 6) * Math.cos(ang);
  const ny = cy + (r - 6) * Math.sin(ang);
  const svg = svgEl('svg', { viewBox: '0 0 120 72', style: 'width:100%;max-width:120px;height:auto;' });
  svg.append(svgEl('path', { d: `M ${cx - r} ${cy} A ${r} ${r} 0 0 1 ${cx + r} ${cy}`, fill: 'none', stroke: '#e2e8f0', 'stroke-width': 10, 'stroke-linecap': 'round' }));
  const ex = cx + r * Math.cos(ang);
  const ey = cy + r * Math.sin(ang);
  svg.append(svgEl('path', { d: `M ${cx - r} ${cy} A ${r} ${r} 0 0 1 ${ex.toFixed(1)} ${ey.toFixed(1)}`, fill: 'none', stroke: color, 'stroke-width': 10, 'stroke-linecap': 'round' }));
  svg.append(svgEl('line', { x1: cx, y1: cy, x2: nx.toFixed(1), y2: ny.toFixed(1), stroke: '#0f172a', 'stroke-width': 2.5, 'stroke-linecap': 'round' }));
  svg.append(svgEl('circle', { cx, cy, r: 4, fill: '#0f172a' }));
  if (label) {
    const tx = svgEl('text', { x: cx, y: 70, 'text-anchor': 'middle', 'font-size': 9.5, 'font-weight': 700, fill: '#475569' });
    tx.textContent = label;
    svg.append(tx);
  }
  return svg;
}

function monthlyBarTarget(months, curMonth) {
  const w = 720; const h = 235; const px = 46; const py = 22; const pw = w - px - 20; const ph = h - py - 34;
  const maxVal = Math.max(1, ...months.flatMap((m) => [num(m.actual), num(m.target)]));
  const svg = svgEl('svg', { viewBox: `0 0 ${w} ${h}`, style: 'width:100%;height:auto;display:block;' });
  for (let g = 0; g <= 4; g += 1) {
    const gy = py + (ph * g) / 4;
    svg.append(svgEl('line', { x1: px, y1: gy, x2: w - 20, y2: gy, stroke: '#e2e8f0', 'stroke-dasharray': g === 4 ? '' : '3 3' }));
    const lbl = svgEl('text', { x: px - 6, y: gy + 4, 'text-anchor': 'end', 'font-size': 10, fill: '#64748b' });
    lbl.textContent = won((maxVal * (4 - g)) / 4);
    svg.append(lbl);
  }
  const step = pw / 12;
  const tPts = [];
  months.forEach((m, i) => {
    const act = num(m.actual);
    const tgt = num(m.target);
    const x = px + i * step + step * 0.2;
    const bw = step * 0.6;
    const bh = (act / maxVal) * ph;
    const isCur = m.month === curMonth;
    svg.append(svgEl('rect', {
      x: x.toFixed(1), y: (py + ph - bh).toFixed(1), width: bw.toFixed(1), height: Math.max(2, bh).toFixed(1),
      rx: 3, fill: isCur ? '#f97316' : '#1e3a8a',
    }));
    const cx = px + i * step + step * 0.5;
    if (act > 0) {
      const vl = svgEl('text', { x: cx.toFixed(1), y: (py + ph - bh - 4).toFixed(1), 'text-anchor': 'middle', 'font-size': 9.5, 'font-weight': 700, fill: isCur ? '#ea580c' : '#334155' });
      vl.textContent = won(act);
      svg.append(vl);
    }
    const ml = svgEl('text', { x: cx.toFixed(1), y: h - 10, 'text-anchor': 'middle', 'font-size': 10.5, 'font-weight': isCur ? 800 : 500, fill: isCur ? '#ea580c' : '#64748b' });
    ml.textContent = `${m.month}월`;
    svg.append(ml);
    tPts.push(`${cx.toFixed(1)},${(py + ph - (tgt / maxVal) * ph).toFixed(1)}`);
  });
  if (tPts.length > 1) svg.append(svgEl('polyline', { points: tPts.join(' '), fill: 'none', stroke: '#ef4444', 'stroke-width': 2.2 }));
  return svg;
}

function radarChart(series, labels) {
  const w = 320; const h = 250; const cx = 160; const cy = 128; const r = 82;
  const svg = svgEl('svg', { viewBox: `0 0 ${w} ${h}`, style: 'width:100%;max-width:340px;margin:0 auto;display:block;' });
  const n = Math.max(3, labels.length);
  const pt = (idx, ratio) => {
    const a = -Math.PI / 2 + (idx * 2 * Math.PI) / n;
    return [cx + r * ratio * Math.cos(a), cy + r * ratio * Math.sin(a)];
  };
  [0.25, 0.5, 0.75, 1].forEach((lvl) => {
    const poly = Array.from({ length: n }, (_, i) => pt(i, lvl).map((v) => v.toFixed(1)).join(',')).join(' ');
    svg.append(svgEl('polygon', { points: poly, fill: 'none', stroke: '#e2e8f0', 'stroke-width': 1 }));
  });
  labels.forEach((lbl, i) => {
    const [x2, y2] = pt(i, 1);
    svg.append(svgEl('line', { x1: cx, y1: cy, x2: x2.toFixed(1), y2: y2.toFixed(1), stroke: '#e2e8f0' }));
    const [lx, ly] = pt(i, 1.24);
    const t = svgEl('text', { x: lx.toFixed(1), y: (ly + 4).toFixed(1), 'text-anchor': 'middle', 'font-size': 10, 'font-weight': 700, fill: '#334155' });
    t.textContent = lbl;
    svg.append(t);
  });
  const palette = ['#2563eb', '#10b981', '#f59e0b', '#8b5cf6'];
  series.slice(0, 4).forEach((s, si) => {
    const col = palette[si % palette.length];
    const poly = s.values.map((v, i) => pt(i, Math.max(0.08, Math.min(1, v / 100))).map((c) => c.toFixed(1)).join(',')).join(' ');
    svg.append(svgEl('polygon', { points: poly, fill: col, 'fill-opacity': 0.16, stroke: col, 'stroke-width': 2 }));
  });
  return svg;
}

function dualAreaChart(rows) {
  const w = 360; const h = 195; const px = 38; const py = 16; const pw = w - px - 12; const ph = h - py - 28;
  const svg = svgEl('svg', { viewBox: `0 0 ${w} ${h}`, style: 'width:100%;height:auto;display:block;' });
  if (!rows.length) return el('p', { class: 'empty' }, '전망 추이 데이터가 없습니다');
  const max = Math.max(1, ...rows.flatMap((r) => [num(r.forecastAmount || r.forecastQuantity), num(r.actualAmount || r.actualQuantity)]));
  const xAt = (i) => px + (rows.length === 1 ? pw / 2 : (i / (rows.length - 1)) * pw);
  const yAt = (v) => py + ph - (num(v) / max) * ph;
  const fPts = rows.map((r, i) => `${xAt(i).toFixed(1)},${yAt(r.forecastAmount || r.forecastQuantity).toFixed(1)}`);
  const aPts = rows.map((r, i) => `${xAt(i).toFixed(1)},${yAt(r.actualAmount || r.actualQuantity).toFixed(1)}`);
  svg.append(svgEl('polygon', { points: `${px},${py + ph} ${fPts.join(' ')} ${xAt(rows.length - 1).toFixed(1)},${py + ph}`, fill: '#2563eb', 'fill-opacity': 0.12 }));
  svg.append(svgEl('polyline', { points: fPts.join(' '), fill: 'none', stroke: '#2563eb', 'stroke-width': 2 }));
  svg.append(svgEl('polygon', { points: `${px},${py + ph} ${aPts.join(' ')} ${xAt(rows.length - 1).toFixed(1)},${py + ph}`, fill: '#10b981', 'fill-opacity': 0.16 }));
  svg.append(svgEl('polyline', { points: aPts.join(' '), fill: 'none', stroke: '#10b981', 'stroke-width': 2 }));
  rows.forEach((r, i) => {
    const lbl = svgEl('text', { x: xAt(i).toFixed(1), y: h - 8, 'text-anchor': 'middle', 'font-size': 9, fill: '#64748b' });
    lbl.textContent = String(r.month || '').slice(5) || `${i + 1}`;
    svg.append(lbl);
  });
  return svg;
}

const initFilters = () => {
  const qs = new URLSearchParams(location.search);
  const now = new Date();
  const [yInit, mInit] = (qs.get('period') || `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`).split('-');
  const selY = $('#sel-year');
  const selM = $('#sel-month');
  for (let y = now.getFullYear() - 2; y <= now.getFullYear() + 1; y += 1) selY.append(el('option', { value: String(y) }, `${y}년`));
  for (let m = 1; m <= 12; m += 1) selM.append(el('option', { value: String(m).padStart(2, '0') }, `${m}월`));
  selY.value = yInit;
  selM.value = mInit;
  if (qs.get('pipeline')) $('#sel-pipeline').value = qs.get('pipeline');
};

let selectedTrendCode = 'OPP_CREATED_AMT';

async function loadAndRender() {
  const year = $('#sel-year').value;
  const month = $('#sel-month').value;
  const period = `${year}-${month}`;
  const pipelineType = $('#sel-pipeline').value;
  $('#period-badge').textContent = `${period}${pipelineType ? ` · ${pipelineType}` : ''}`;
  const root = $('#root');
  root.replaceChildren(el('div', { class: 'gate-box' }, el('p', { class: 'empty' }, 'KPI 리포트 데이터를 집계 중입니다...')));

  const [kpiSum, trend, meeting, crm, prm, pipeDash, srSum, clSum, mdmQ] = await Promise.all([
    api(`/kpis/summary?period=${period}`).catch(() => ({ items: [] })),
    api(`/kpis/${encodeURIComponent(selectedTrendCode)}/trend?year=${year}`).catch(() => ({ months: [] })),
    api('/sales-meeting').catch(() => ({ stages: [], topDeals: [], winLoss: [] })),
    api('/dashboards/crm-overview?topN=10').catch(() => ({ kpis: {}, teamPerformance: [], forecastTrend: [] })),
    api('/dashboards/prm-overview').catch(() => ({ kpis: {}, partnerBoard: [] })),
    api(`/dashboards/pipeline${pipelineType ? `?pipelineType=${encodeURIComponent(pipelineType)}` : ''}`).catch(() => ({ byPipeline: [] })),
    api('/service-requests/summary').catch(() => ({ slaComplianceRate: 0, openCount: 0, overdueCount: 0 })),
    api('/customer-claims/summary').catch(() => ({ referredCount: 0, responseReadyCount: 0 })),
    api('/mdm/quality').catch(() => ({ scores: {} })),
  ]);

  const byCode = Object.fromEntries((kpiSum.items || []).map((i) => [i.kpiCode, i]));
  const months = trend.months || [];
  const sparkVals = months.slice(-6).map((m) => num(m.actual));
  const row1Codes = ['LEAD_CREATED_CNT', 'OPP_CREATED_CNT', 'OPP_CREATED_AMT', 'WIN_RATE', 'STAGE_LEAD_TIME'];

  const row1Cards = row1Codes.map((code) => {
    const k = byCode[code] || { kpiCode: code, label: code, actual: 0, target: 0, unit: '', status: 'YELLOW' };
    const lower = code === 'STAGE_LEAD_TIME';
    const d = arrowInfo(k.actual, k.target, lower);
    const visual = lower
      ? needleGauge(k.actual, Math.max(k.target * 1.5, k.actual, 14), sigColor(k.status), `목표 ${k.target}${k.unit}`)
      : sparkline(sparkVals.length >= 2 ? sparkVals : [0, num(k.actual)], sigColor(k.status));
    return el('div', { class: 'kpi-card' },
      el('div', { class: 'kpi-stat-top' },
        el('span', { class: 'kpi-stat-label' }, k.label),
        el('span', { class: `sig ${k.status || 'YELLOW'}` }, k.status || 'YELLOW')),
      el('div', { class: 'kpi-stat-top' },
        el('div', { class: 'kpi-stat-val' }, fmtVal(k.actual, k.unit)),
        visual),
      el('div', { class: 'kpi-stat-meta' },
        el('span', {}, `목표 ${fmtVal(k.target, k.unit)}`),
        el('span', { class: d.cls }, d.text)));
  });

  const trendSel = el('select', { 'aria-label': '추이 지표' },
    ...(kpiSum.items || []).map((k) => el('option', { value: k.kpiCode }, k.label)));
  trendSel.value = selectedTrendCode;
  trendSel.addEventListener('change', () => { selectedTrendCode = trendSel.value; loadAndRender(); });

  const qualK = byCode.LEAD_QUAL_RATE || { actual: 0, target: 60 };
  const convK = byCode.LEAD_CONV_RATE || { actual: 0, target: 50 };
  const slaRate = srSum.slaComplianceRate == null ? 0 : num(srSum.slaComplianceRate);
  const microTiles = el('div', { class: 'micro-stack' },
    el('div', { class: 'micro-tile' }, miniDonut(qualK.actual, '#2563eb'),
      el('div', {}, el('strong', {}, 'Lead 평가 비율'), el('small', {}, `실적 ${pct(qualK.actual)} · 목표 ${pct(qualK.target)}`))),
    el('div', { class: 'micro-tile' }, miniDonut(convK.actual, '#8b5cf6'),
      el('div', {}, el('strong', {}, 'Lead 전환 비율'), el('small', {}, `실적 ${pct(convK.actual)} · 목표 ${pct(convK.target)}`))),
    el('div', { class: 'micro-tile' }, miniDonut(slaRate, '#10b981'),
      el('div', {}, el('strong', {}, '서비스 SLA 준수율'), el('small', {}, `미해결 ${srSum.openCount ?? 0} · QMS 대기 ${clSum.referredCount ?? 0}`))));

  const page1 = el('section', { class: 'kpi-page' },
    el('div', { class: 'kpi-page-head' },
      el('h2', {}, '1 / 2 · 핵심 KPI 요약 및 연간 추이'),
      el('span', {}, `기준 기간: ${period} · 당월 강조: 주황색 / 목표선: 빨강`)),
    el('div', { class: 'kpi-row-5' }, ...row1Cards),
    el('div', { class: 'kpi-row-2-1' },
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, `12개월 목표 대비 실적 (${year})`), trendSel),
        monthlyBarTarget(months, Number(month)),
        el('div', { class: 'legend-row' },
          el('span', {}, el('i', { class: 'legend-dot', style: 'background:#1e3a8a' }), '전월 실적'),
          el('span', {}, el('i', { class: 'legend-dot', style: 'background:#f97316' }), '당월 실적'),
          el('span', {}, el('i', { class: 'legend-dot', style: 'background:#ef4444' }), '목표선(Target)'))),
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, '핵심 전환 · SLA 지표')),
        microTiles)));

  // ---------- Page 2: 레이더 차트 · Deal Class · Win/Loss · MDM 품질 · 전망 · 랭킹 ----------
  const pipes = pipeDash.byPipeline || [];
  const maxPipeCnt = Math.max(1, ...pipes.map((p) => num(p.opportunityCount)));
  const maxPipeAmt = Math.max(1, ...pipes.map((p) => num(p.expectedAmount)));
  const radarSeries = (pipes.length ? pipes : [{ pipelineType: 'STANDARD', opportunityCount: 0, openCount: 0, wonCount: 0, expectedAmount: 0, weightedAmount: 0 }])
    .map((p) => {
      const cnt = num(p.opportunityCount);
      const wr = cnt > 0 ? (num(p.wonCount) / cnt) * 100 : 0;
      const openR = cnt > 0 ? (num(p.openCount) / cnt) * 100 : 0;
      const wtR = num(p.expectedAmount) > 0 ? (num(p.weightedAmount) / num(p.expectedAmount)) * 100 : 0;
      return { name: p.pipelineType, values: [(cnt / maxPipeCnt) * 100, (num(p.expectedAmount) / maxPipeAmt) * 100, wr, openR, wtR] };
    });
  const palette = ['#2563eb', '#10b981', '#f59e0b', '#8b5cf6'];

  const dealTable = (meeting.stages || []).length
    ? el('table', { class: 'kpi-table' },
      el('thead', {}, el('tr', {}, el('th', {}, '단계'), el('th', { class: 'num' }, '건수'), el('th', { class: 'num' }, '금액'), el('th', { class: 'num' }, 'A'), el('th', { class: 'num' }, 'B'), el('th', { class: 'num' }, 'C'))),
      el('tbody', {}, ...(meeting.stages || []).map((s) => el('tr', {},
        el('td', {}, s.stage), el('td', { class: 'num' }, String(s.count)), el('td', { class: 'num' }, `₩${won(s.amountKrw)}`),
        el('td', { class: 'num' }, String(s.classA)), el('td', { class: 'num' }, String(s.classB)), el('td', { class: 'num' }, String(s.classC))))))
    : el('p', { class: 'empty' }, '단계별 데이터가 없습니다');

  const winRate = num((byCode.WIN_RATE || {}).actual);
  const wlRows = (meeting.winLoss || []).slice(0, 6);
  const wlTable = wlRows.length
    ? el('table', { class: 'kpi-table' },
      el('thead', {}, el('tr', {}, el('th', {}, '구분'), el('th', {}, '사유 코드'), el('th', { class: 'num' }, '건수'))),
      el('tbody', {}, ...wlRows.map((w) => el('tr', {}, el('td', {}, w.status), el('td', {}, w.code), el('td', { class: 'num' }, String(w.count))))))
    : el('p', { class: 'empty' }, '종결된 Win/Loss 이력이 없습니다');

  const sc = mdmQ.scores || {};
  const mdmCell = (title, val, thresh) => {
    const v = num(val);
    const col = v >= thresh ? '#10b981' : v >= thresh - 10 ? '#f59e0b' : '#ef4444';
    return el('div', { class: 'mdm-gauge-cell' }, needleGauge(v, 100, col), el('strong', {}, pct(v)), el('small', {}, title));
  };

  const rankItems = [
    ...(crm.teamPerformance || []).map((t) => ({ name: t.ownerName || t.ownerId, sub: `기회 ${t.opportunityCount || 0} · 수주 ${t.wonCount || 0}`, val: `₩${won(t.pipelineAmount || t.wonAmount || 0)}`, sort: num(t.pipelineAmount || t.wonAmount) })),
    ...(prm.partnerBoard || []).map((p) => ({ name: `[PRM] ${p.partnerName || p.partnerUserId}`, sub: `등급 ${p.tier || '-'} · 전환 ${p.convertedCount || 0}`, val: `₩${won(p.quotaKrw || 0)}`, sort: num(p.quotaKrw) })),
  ].sort((a, b) => b.sort - a.sort).slice(0, 6);

  const page2 = el('section', { class: 'kpi-page kpi-page-break' },
    el('div', { class: 'kpi-page-head' },
      el('h2', {}, '2 / 2 · 파이프라인 레이더 · Deal Class · 품질 · 랭킹'),
      el('span', {}, `AX-CRM 상세 운영 리포트 · PRM Deal 승인율 ${pct(prm.kpis?.approvalRate)} · 전환율 ${pct(prm.kpis?.conversionRate)}`)),
    el('div', { class: 'kpi-row-3' },
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, '파이프라인 다차원 비교 (레이더)')),
        radarChart(radarSeries, ['건수', '규모', '수주율', '오픈비중', '가중비율']),
        el('div', { class: 'legend-row' }, ...radarSeries.map((s, i) => el('span', {}, el('i', { class: 'legend-dot', style: `background:${palette[i % palette.length]}` }), s.name)))),
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, 'Deal Class A/B/C · Stage 현황')),
        dealTable),
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, '수주 성공률 & Win/Loss 사유')),
        el('div', { style: 'text-align:center' }, needleGauge(winRate, 100, winRate >= 40 ? '#10b981' : '#f59e0b', `Win Rate ${pct(winRate)}`)),
        wlTable)),
    el('div', { class: 'kpi-row-3' },
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, 'MDM 데이터 품질 3대 지표')),
        el('div', { class: 'mdm-gauge-grid' },
          mdmCell('완전성', sc.completeness, 95),
          mdmCell('유효성', sc.validity, 98),
          mdmCell('정확성', sc.accuracy, 98))),
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, '월별 전망 vs 실적 (이중 영역)')),
        dualAreaChart(crm.forecastTrend || []),
        el('div', { class: 'legend-row' },
          el('span', {}, el('i', { class: 'legend-dot', style: 'background:#2563eb' }), '전망(Forecast)'),
          el('span', {}, el('i', { class: 'legend-dot', style: 'background:#10b981' }), '실적(Actual)'))),
      el('div', { class: 'kpi-card' },
        el('div', { class: 'kpi-card-head' }, el('h3', {}, 'Sales & Partner 랭킹 (Top 6)')),
        rankItems.length
          ? el('div', { class: 'rank-list' }, ...rankItems.map((r, i) => el('div', { class: 'rank-item' },
            el('span', { class: `rank-no ${i < 3 ? `top${i + 1}` : ''}` }, String(i + 1)),
            el('div', {}, el('strong', {}, r.name), el('div', { style: 'font-size:0.7rem;color:#64748b' }, r.sub)),
            el('strong', {}, r.val))))
          : el('p', { class: 'empty' }, '랭킹 데이터가 없습니다'))));

  root.replaceChildren(page1, page2);
}

// 버튼 바인딩
initFilters();
$('#sel-year').addEventListener('change', loadAndRender);
$('#sel-month').addEventListener('change', loadAndRender);
$('#sel-pipeline').addEventListener('change', loadAndRender);
$('#btn-refresh').addEventListener('click', loadAndRender);
$('#btn-print').addEventListener('click', () => window.print());
$('#btn-back').addEventListener('click', () => {
  window.close();
  // 브라우저 보안 정책으로 닫히지 않은 경우 원래 메인 화면으로 복귀한다.
  setTimeout(() => { if (!window.closed) location.href = './crm.html#dashboard'; }, 120);
});

(async () => {
  try {
    const user = await start();
    if (!user) {
      $('#root').replaceChildren(el('div', { class: 'gate-box' },
        el('h3', {}, 'AX-CRM KPI 리포트'),
        el('p', { class: 'empty' }, '로그인이 필요합니다.'),
        el('button', { type: 'button', class: 'kpi-btn primary', onclick: () => login() }, 'Keycloak으로 로그인')));
      return;
    }
    const roles = user.roles || [];
    const isPartnerOnly = roles.includes('crm:partner-sales') && !roles.some((r) => ['crm:sales-representative', 'crm:sales-manager', 'crm:admin', 'platform:executive'].includes(r));
    if (isPartnerOnly) {
      $('#root').replaceChildren(el('div', { class: 'gate-box' },
        el('h3', {}, '접근 제한'),
        el('p', { class: 'empty' }, 'KPI 리포트는 내부 영업·관리 사용자 전용 화면입니다.'),
        el('button', { type: 'button', class: 'kpi-btn back', onclick: () => { window.close(); setTimeout(() => { location.href = './crm.html'; }, 120); } }, '메인으로 돌아가기')));
      return;
    }
    await loadAndRender();
  } catch (err) {
    $('#root').replaceChildren(el('div', { class: 'gate-box' },
      el('h3', {}, 'KPI 리포트 오류'),
      el('p', { class: 'empty' }, err.message || String(err))));
  }
})();
