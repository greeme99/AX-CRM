// AX-CRM 포털 다국어(KO/EN) 리소스 및 번역 헬퍼를 제공한다.
const STORAGE_KEY = 'ax_crm_lang';

const DICT = {
  en: {
    'Lead': 'Lead',
    'Opportunity': 'Opportunity',
    '물량 전망': 'Forecast',
    '고객 정보': 'Contacts',
    '서비스 요청': 'Service Requests',
    '고객 클레임': 'Customer Claims',
    '영업 분석': 'Analytics',
    '환율': 'FX Rates',
    '파트너': 'Partner',
    '영업일보': 'Daily Report',
    '영업': 'Sales',
    '서비스': 'Service',
    '분석': 'Analytics',
    '기준정보': 'Master Data',
    'Lead 관리': 'Lead Management',
    'Opportunity 파이프라인': 'Opportunity Pipeline',
    '월별 물량 전망': 'Monthly Forecast',
    '고객 정보·타임라인': 'Contacts & Timeline',
    '파트너 Deal·견적': 'Partner Deal & Quote',
    '서비스 요청·SLA': 'Service Requests & SLA',
    '고객 클레임·QMS 이관': 'Claims & QMS',
    '영업 분석·AI 제안': 'Analytics & AI',
    '환율 관리': 'FX Management',
    '영업일보 작성·검토': 'Daily Sales Report',
    '등록된 데이터가 없습니다': 'No records found',
    '작업': 'Actions',
    '취소': 'Cancel',
    '저장': 'Save',
    '테이블': 'Table',
    '칸반 보드': 'Kanban',
    '인쇄': 'Print',
  },
};

export function getLang() {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'en' ? 'en' : 'ko';
  } catch {
    return 'ko';
  }
}

export function toggleLang() {
  const next = getLang() === 'ko' ? 'en' : 'ko';
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // ignore storage errors
  }
  return next;
}

export function t(ko) {
  if (getLang() === 'ko') return ko;
  return DICT.en[ko] || ko;
}

export function applyStaticI18n(root = document) {
  const lang = getLang();
  document.documentElement.lang = lang;
  root.querySelectorAll('[data-i18n]').forEach((node) => {
    if (!node.dataset.i18nKo) node.dataset.i18nKo = node.textContent.trim();
    node.textContent = lang === 'ko' ? node.dataset.i18nKo : (DICT.en[node.dataset.i18nKo] || node.dataset.i18nKo);
  });
  const btn = document.getElementById('lang-toggle');
  if (btn) btn.textContent = lang === 'ko' ? 'EN' : 'KO';
}
