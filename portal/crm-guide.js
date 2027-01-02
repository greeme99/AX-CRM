// AX-CRM 사용자 가이드 전체 화면(STD-UI-10 4.5절): E2E 시나리오 · Playbook · 사용설명서.
import { api, login, start } from './crm-sso.js';
import { E2E, PLAYBOOKS, MANUAL } from './crm-guide-data.js';

const $ = (sel) => document.querySelector(sel);
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === false) continue;
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat(Infinity).filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

const URL_PROGRESS = '/me/playbook-progress';
let tab = 'playbook';
let bookId = PLAYBOOKS[0].id;
let progress = {};
let notice = '';

const doneCount = (c) => (progress[c.id] || []).filter((i) => i < c.steps.length).length;
const mark = (c) => (doneCount(c) === 0 ? ['○', '시작 전'] : doneCount(c) >= c.steps.length ? ['●', '완료'] : ['◐', '진행 중']);
const casesOf = (book) => book.chapters.flatMap((c) => c.cases);
const sum = (list, f) => list.reduce((n, c) => n + f(c), 0);
const ratio = (list) => {
  const total = sum(list, (c) => c.steps.length);
  return total ? Math.round((sum(list, doneCount) / total) * 100) : 0;
};
const complete = (list) => list.filter((c) => doneCount(c) >= c.steps.length).length;
const bar = (pct) => el('span', {}, el('span', { class: 'g-bar' }, el('span', { style: `width:${pct}%` })), `${pct}%`);
const jump = (id) => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth' });

async function saveCases(changed) {
  Object.assign(progress, changed);
  notice = '';
  draw();
  try { await api(URL_PROGRESS, { method: 'PATCH', body: { cases: changed } }); } catch (err) { notice = `진도를 저장하지 못했습니다 — ${err.message}`; draw(); }
}

// 업무 화면은 원래 창에서 연다. 창이 닫혔으면 새로 열린다.
const openScreen = (screen) => window.open(`./crm.html#${screen}`, 'ax-crm-main')?.focus();
// 업무 창에서 연 가이드는 창을 닫아 그 화면으로 돌아가고, 직접 연 경우에는 메인 화면으로 이동한다.
function goMain(ev) {
  ev.preventDefault();
  // 같은 탭에 열린 경우(opener 가 자기 자신)에는 닫지 않는다.
  const main = window.opener;
  if (main && main !== window && !main.closed) { main.focus(); window.close(); }
  else location.href = './crm.html';
}
document.querySelectorAll('[data-home]').forEach((a) => a.addEventListener('click', goMain));
const links = (path) => el('p', { class: 'g-links' }, path.map((p) => el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => openScreen(p.tab) }, `${p.label} →`)));
const list = (tag, items) => el(tag, {}, items.map((x) => el('li', {}, x)));
const defs = (pairs) => el('dl', {}, pairs.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, Array.isArray(v) ? v.join(' ') : v)]));
const sideItem = (label, target, sub) => el('button', { type: 'button', class: 'g-item', onclick: () => jump(target) }, label, sub && el('small', {}, sub));

// ---------- E2E ----------
const e2eSide = () => [el('h2', {}, 'E2E 시나리오'), E2E.map((s) => sideItem(`${s.id} ${s.title}`, s.id, `${s.division} · ${s.status}`))];
const e2eMain = () => [
  el('h1', {}, 'E2E 시나리오'),
  el('p', { class: 'g-lead' }, '업무가 처음부터 끝까지 이어지는지 확인한 결과입니다. 실측 결과는 2027-01-02 개발 환경 기준이며 운영 환경 검증은 별도입니다.'),
  E2E.map((s) => el('article', { class: 'g-card', id: s.id },
    el('p', {}, el('code', {}, s.id), ` ${s.division} `, el('strong', { class: `g-status g-${s.status === '통과' ? 'ok' : s.status === '수정됨' ? 'fix' : 'no'}` }, s.status)),
    el('h3', {}, s.title), list('ol', s.steps),
    el('p', {}, el('b', {}, '기대 결과'), ` — ${s.expected}`),
    el('p', {}, el('b', {}, '실측 결과'), ` — ${s.actual}`),
    links(s.path))),
];

// ---------- Playbook ----------
const chips = (cases) => el('div', { class: 'g-chips' }, cases.map((c) => el('button', { type: 'button', class: 'g-chip', onclick: () => jump(`case-${c.id}`) }, `${mark(c)[0]} ${c.id}`)));

const playbookSide = () => [
  el('h2', {}, '플레이북'),
  PLAYBOOKS.map((b) => [
    el('button', { type: 'button', class: 'g-item', 'aria-current': b.id === bookId ? 'true' : undefined, onclick: () => { bookId = b.id; draw(); window.scrollTo(0, 0); } },
      el('span', { class: 'g-code' }, el('span', {}, b.code), el('span', {}, `${ratio(casesOf(b))}%`)), b.title),
    b.id === bookId && el('div', { class: 'g-chapters' }, b.chapters.map((ch) => [
      sideItem(ch.title, `ch-${ch.id}`, `${complete(ch.cases)}/${ch.cases.length} 완료`), chips(ch.cases),
    ])),
  ]),
];

function caseDetail(c) {
  const checked = new Set(progress[c.id] || []);
  const [symbol, label] = mark(c);
  return el('article', { class: 'g-card', id: `case-${c.id}` },
    el('h3', {}, el('code', {}, c.id), ` ${c.question} `, el('span', { class: 'g-state' }, `${symbol} ${label} ${doneCount(c)}/${c.steps.length}`)),
    el('h4', {}, '준비'), defs(c.prep), links(c.path),
    el('h4', {}, '따라 하기 체크리스트 ', el('button', { type: 'button', class: 'btn btn-secondary', onclick: () => saveCases({ [c.id]: c.steps.map((_, i) => i) }) }, '모두 체크')),
    el('ul', { class: 'g-check' }, c.steps.map((text, i) => el('li', {}, el('label', {},
      el('input', { type: 'checkbox', checked: checked.has(i), onchange: (ev) => { const next = new Set(progress[c.id] || []); ev.target.checked ? next.add(i) : next.delete(i); saveCases({ [c.id]: [...next].sort((a, b) => a - b) }); } }),
      ` ${text}`)))),
    el('p', {}, el('b', {}, '확인 기준'), ` — ${c.check}`),
    el('details', {}, el('summary', {}, '더 알아보기'), defs(c.more)));
}

function playbookMain() {
  const book = PLAYBOOKS.find((b) => b.id === bookId);
  const all = casesOf(book);
  const next = all.find((c) => doneCount(c) < c.steps.length) || all[0];
  const started = all.some((c) => doneCount(c) > 0);
  return [
    el('h1', {}, '플레이북'),
    el('p', { class: 'g-lead' }, '현장에서 실제로 묻는 질문을 화면 순서와 테스트 데이터로 풉니다. 왼쪽 메뉴에서 플레이북과 장을 고르세요. 화면 하나하나의 사용법은 ', el('a', { href: '#manual' }, '사용설명서'), '에 있습니다.'),
    el('section', { class: 'g-card' },
      el('code', {}, book.code), el('h2', {}, book.title), el('p', {}, book.summary), el('p', {}, el('b', {}, '대상'), ` ${book.audience}`),
      el('div', { class: 'g-progress' },
        el('div', { class: 'g-progress-head' },
          el('span', {}, el('b', {}, '진도표'), ` · 사례 ${complete(all)}/${all.length} 완료, 단계 ${sum(all, doneCount)}/${sum(all, (c) => c.steps.length)}`),
          el('span', { class: 'g-links' },
            el('button', { type: 'button', class: 'btn btn-primary', onclick: () => jump(`case-${next.id}`) }, `${started ? '이어서 하기' : '처음부터 시작'}: ${next.id} →`),
            el('button', { type: 'button', class: 'btn btn-secondary', disabled: !started, onclick: () => { if (confirm('이 플레이북의 진도를 지울까요?')) saveCases(Object.fromEntries(all.map((c) => [c.id, []]))); } }, '진도 초기화'))),
        el('p', {}, bar(ratio(all))),
        el('table', {},
          el('thead', {}, el('tr', {}, el('th', {}, '장'), el('th', {}, '사례'), el('th', {}, '진도'))),
          el('tbody', {}, book.chapters.map((ch) => el('tr', {}, el('td', {}, `${ch.title} ${complete(ch.cases)}/${ch.cases.length}`), el('td', {}, chips(ch.cases)), el('td', {}, bar(ratio(ch.cases))))))),
        el('p', { class: 'status-line' }, '진도는 로그인한 계정에 저장됩니다. 다른 PC나 브라우저에서 같은 계정으로 열어도 이어집니다.'))),
    book.chapters.map((ch) => el('section', { id: `ch-${ch.id}` },
      el('h2', {}, ch.title), el('p', {}, ch.intro),
      el('p', {}, `사례 ${complete(ch.cases)}/${ch.cases.length} 완료 `, bar(ratio(ch.cases))),
      el('div', { class: 'g-flow' }, ch.cases.flatMap((c, i) => [
        i ? el('span', { 'aria-hidden': 'true' }, '→') : null,
        el('button', { type: 'button', class: 'g-node', onclick: () => jump(`case-${c.id}`) },
          el('span', { class: 'g-code' }, el('span', {}, `${mark(c)[0]} ${c.id}`), el('span', {}, `${mark(c)[1]} ${doneCount(c)}/${c.steps.length}`)), c.question),
      ])),
      ch.cases.map(caseDetail))),
  ];
}

// ---------- 사용설명서 ----------
const manualSide = () => [el('h2', {}, '사용설명서 목차'), MANUAL.map((t) => sideItem(t.title, t.id))];
const manualMain = () => [
  el('h1', {}, '사용설명서'),
  el('p', { class: 'g-lead' }, '화면별 목적, 메뉴 경로, 사용법, 용어, 알아 둘 지식입니다.'),
  MANUAL.map((t) => el('section', { class: 'g-card', id: t.id }, el('h2', {}, t.title), el('p', {}, el('b', {}, '목적'), ` — ${t.purpose}`), links(t.path),
    el('h4', {}, '사용법'), list('ol', t.steps),
    el('h4', {}, '용어'), defs(t.terms),
    el('h4', {}, '알아 둘 지식'), list('ul', t.knowledge))),
];

const VIEWS = { e2e: [e2eSide, e2eMain], playbook: [playbookSide, playbookMain], manual: [manualSide, manualMain] };

function draw() {
  const [side, main] = VIEWS[tab];
  const y = window.scrollY;
  document.querySelectorAll('.g-tabs > a').forEach((a) => (a.dataset.tab === tab ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current')));
  $('#guide-side').replaceChildren(...[el('a', { href: './crm.html', class: 'g-back', onclick: goMain }, '← 메인 화면'), side()].flat(3).filter(Boolean));
  $('#guide-body').replaceChildren(...[notice && el('p', { class: 'status-line err', role: 'alert' }, notice), main()].flat(3).filter(Boolean));
  window.scrollTo(0, y);
}

function route() {
  const next = location.hash.slice(1);
  if (!Object.hasOwn(VIEWS, next)) return;
  tab = next;
  draw();
  window.scrollTo(0, 0);
}

// 로그인 왕복에서는 # 뒤 값이 사라지므로 탭을 잠시 보관한다.
if (Object.hasOwn(VIEWS, location.hash.slice(1))) sessionStorage.setItem('ax.crm.guide.tab', location.hash.slice(1));
$('#login').addEventListener('click', () => login().catch((e) => { $('#gate-error').textContent = e.message; }));
window.addEventListener('hashchange', route);

try {
  const user = await start();
  if (user) {
    tab = sessionStorage.getItem('ax.crm.guide.tab') || 'playbook';
    $('#app').hidden = false;
    draw();
    try { progress = (await api(URL_PROGRESS)).progress || {}; } catch (err) { notice = `진도를 불러오지 못했습니다 — ${err.message}`; }
    history.replaceState(history.state, '', `#${tab}`);
    draw();
  } else {
    $('#gate').hidden = false;
  }
} catch (err) {
  $('#gate').hidden = false;
  $('#gate-error').textContent = err.message;
}
