// AX-CRM 사용자 가이드 창(STD-UI-10 4.5절): E2E 시나리오 · Playbook · 사용설명서 3탭.
import { api } from './crm-sso.js';
import { E2E, PLAYBOOKS, MANUAL } from './crm-guide-data.js';

const $ = (sel) => document.querySelector(sel);
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === false) continue;
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

const URL = '/me/playbook-progress';
const cases = PLAYBOOKS.flatMap((b) => b.chapters.flatMap((c) => c.cases));
let tab = 'e2e';
let bookId = PLAYBOOKS[0].id;
let progress = {};
let notice = '';

const doneCount = (c) => (progress[c.id] || []).filter((i) => i < c.steps.length).length;
const mark = (done, total) => (done === 0 ? ['○', '시작 전'] : done >= total ? ['●', '완료'] : ['◐', '진행 중']);
const ratio = (list) => {
  const total = list.reduce((n, c) => n + c.steps.length, 0);
  return total ? Math.round((list.reduce((n, c) => n + doneCount(c), 0) / total) * 100) : 0;
};
const bar = (pct) => el('span', { class: 'g-bar' }, el('span', { style: `width:${pct}%` }), ` `);

async function saveCases(changed) {
  Object.assign(progress, changed);
  notice = '';
  draw();
  try { await api(URL, { method: 'PATCH', body: { cases: changed } }); } catch (err) { notice = `진도를 저장하지 못했습니다 — ${err.message}`; draw(); }
}

function go(screen) {
  $('#guide-dialog').close();
  document.querySelector(`.ep-nav [data-tab="${screen}"]`)?.click();
}
const links = (path) => el('p', { class: 'g-links' }, path.map((p) => el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => go(p.tab) }, `${p.label} →`)));
const list = (tag, items) => el(tag, {}, items.map((x) => el('li', {}, x)));

function e2eView() {
  return el('div', {}, E2E.map((s) => el('article', { class: 'g-card' },
    el('p', {}, el('code', {}, s.id), ` ${s.division} `, el('strong', { class: `g-status g-${s.status === '통과' ? 'ok' : s.status === '수정됨' ? 'fix' : 'no'}` }, s.status)),
    el('h3', {}, s.title), list('ol', s.steps),
    el('p', {}, el('b', {}, '기대 결과'), ` — ${s.expected}`),
    el('p', {}, el('b', {}, '실측 결과'), ` — ${s.actual}`),
    links(s.path))), el('p', { class: 'status-line' }, '실측 결과는 2027-01-01 개발 환경에서 확인한 값입니다. 운영 환경 검증은 별도입니다.'));
}

function caseView(c) {
  const checked = new Set(progress[c.id] || []);
  const [symbol, label] = mark(doneCount(c), c.steps.length);
  return el('article', { class: 'g-card', id: `case-${c.id}` },
    el('h4', {}, el('code', {}, c.id), ` ${c.question} `, el('span', { class: 'g-state' }, `${symbol} ${label} ${doneCount(c)}/${c.steps.length}`)),
    el('h5', {}, '준비'), el('dl', {}, c.prep.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, v)])), links(c.path),
    el('h5', {}, '따라 하기 체크리스트 ', el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => saveCases({ [c.id]: c.steps.map((_, i) => i) }) }, '모두 체크')),
    el('ul', { class: 'g-check' }, c.steps.map((text, i) => el('li', {}, el('label', {},
      el('input', { type: 'checkbox', checked: checked.has(i), onchange: (ev) => { const next = new Set(progress[c.id] || []); ev.target.checked ? next.add(i) : next.delete(i); saveCases({ [c.id]: [...next].sort((a, b) => a - b) }); } }),
      ` ${text}`)))),
    el('p', {}, el('b', {}, '확인 기준'), ` — ${c.check}`),
    el('details', {}, el('summary', {}, '더 알아보기'), el('dl', {}, c.more.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, Array.isArray(v) ? v.join(' ') : v)]))));
}

const jump = (id) => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth' });

function playbookView() {
  const book = PLAYBOOKS.find((b) => b.id === bookId);
  const all = book.chapters.flatMap((c) => c.cases);
  const nextCase = all.find((c) => doneCount(c) < c.steps.length) || all[0];
  const started = all.some((c) => doneCount(c) > 0);
  return el('div', { class: 'g-pb' },
    el('nav', { 'aria-label': '플레이북 목록', class: 'g-side' },
      PLAYBOOKS.map((b) => el('button', { type: 'button', class: 'g-side-item', 'aria-current': b.id === bookId ? 'true' : undefined, onclick: () => { bookId = b.id; draw(); } }, `${b.code} ${b.title} ${ratio(b.chapters.flatMap((c) => c.cases))}%`)),
      book.chapters.map((ch) => el('button', { type: 'button', class: 'g-side-item g-side-sub', onclick: () => jump(`ch-${ch.id}`) }, `${ch.title} ${ratio(ch.cases)}%`))),
    el('div', {},
      el('section', { class: 'g-card' }, el('h3', {}, book.title), el('p', {}, book.summary), el('p', {}, `대상 ${book.audience}`),
        el('h4', {}, `진도표 · 단계 ${all.reduce((n, c) => n + doneCount(c), 0)}/${all.reduce((n, c) => n + c.steps.length, 0)}`),
        el('table', { class: 'ep-table' }, el('tbody', {}, book.chapters.map((ch) => el('tr', {}, el('td', {}, ch.title), el('td', {}, ch.cases.map((c) => el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => jump(`case-${c.id}`) }, `${mark(doneCount(c), c.steps.length)[0]} ${c.id}`))), el('td', {}, bar(ratio(ch.cases)), ` ${ratio(ch.cases)}%`))))),
        el('p', { class: 'g-links' },
          el('button', { type: 'button', class: 'btn btn-primary', onclick: () => jump(`case-${nextCase.id}`) }, `${started ? '이어서 하기' : '처음부터 시작'}: ${nextCase.id} →`),
          el('button', { type: 'button', class: 'btn btn-secondary', disabled: !started, onclick: () => { if (confirm('이 플레이북의 진도를 지울까요?')) saveCases(Object.fromEntries(all.map((c) => [c.id, []]))); } }, '진도 초기화')),
        el('p', { class: 'status-line' }, '진도는 로그인한 계정에 저장됩니다.')),
      book.chapters.map((ch) => el('section', { id: `ch-${ch.id}` }, el('h3', {}, ch.title), el('p', {}, ch.intro),
        el('p', { class: 'g-flow' }, ch.cases.flatMap((c, i) => [i ? ' → ' : null, el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => jump(`case-${c.id}`) }, `${mark(doneCount(c), c.steps.length)[0]} ${c.id}`)]), ' → ', el('span', {}, '● 장 완료')),
        ch.cases.map(caseView)))));
}

function manualView() {
  return el('div', {},
    el('nav', { 'aria-label': '사용설명서 목차', class: 'g-card' }, el('ol', {}, MANUAL.map((t) => el('li', {}, el('button', { type: 'button', class: 'g-side-item', onclick: () => jump(t.id) }, t.title))))),
    MANUAL.map((t) => el('section', { class: 'g-card', id: t.id }, el('h3', {}, t.title), el('p', {}, el('b', {}, '목적'), ` — ${t.purpose}`), links(t.path),
      el('h5', {}, '사용법'), list('ol', t.steps),
      el('h5', {}, '용어'), el('dl', {}, t.terms.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, v)])),
      el('h5', {}, '알아 둘 지식'), list('ul', t.knowledge))));
}

const TABS = [['e2e', `E2E 시나리오 (${E2E.length})`, e2eView], ['playbook', `Playbook (${cases.length})`, playbookView], ['manual', `사용설명서 (${MANUAL.length})`, manualView]];

function draw() {
  const dialog = $('#guide-dialog');
  const body = $('#guide-body');
  const top = body.scrollTop;
  dialog.classList.toggle('wide', tab === 'playbook');
  $('#guide-tabs').replaceChildren(...TABS.map(([id, label]) => el('button', { type: 'button', role: 'tab', 'aria-selected': String(tab === id), onclick: () => { tab = id; body.scrollTop = 0; draw(); } }, label)));
  body.replaceChildren(...[notice && el('p', { class: 'status-line err', role: 'alert' }, notice), TABS.find(([id]) => id === tab)[2]()].filter(Boolean));
  body.scrollTop = top;
}

$('#guide-open').addEventListener('click', async () => {
  $('#guide-dialog').showModal();
  notice = '';
  draw();
  try { progress = (await api(URL)).progress || {}; } catch (err) { notice = `진도를 불러오지 못했습니다 — ${err.message}`; }
  draw();
});
$('#guide-close').addEventListener('click', () => $('#guide-dialog').close());
