// AX-CRM 포털 다국어(KO/EN/ZH/ES) 리소스 및 번역 헬퍼를 제공한다.
const STORAGE_KEY = 'ax_crm_lang';
const SUPPORTED = ['ko', 'en', 'zh', 'es'];

const DICT = {
  en: {
    'Lead': 'Lead',
    '대시보드': 'Dashboard',
    '통합 대시보드': 'Unified Dashboard',
    'Opportunity': 'Opportunity',
    '물량 전망': 'Forecast',
    '고객 정보': 'MDM',
    'MDM': 'MDM',
    'MDM 마스터 관리': 'MDM Master Data',
    '기준정보 (MDM)': 'Master Data (MDM)',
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
    '영업일보 작성·검토': 'Daily Report & Approval',
    '등록된 데이터가 없습니다': 'No records found',
    '작업': 'Actions',
    '취소': 'Cancel',
    '사용자 가이드': 'User Guide',
    '저장': 'Save',
    '테이블': 'Table',
    '칸반 보드': 'Kanban',
    '인쇄': 'Print',
  },
  zh: {
    'Lead': '潜在客户',
    '대시보드': '仪表盘',
    '통합 대시보드': '综合仪表盘',
    'Opportunity': '商机',
    '물량 전망': '销量预测',
    '고객 정보': 'MDM',
    'MDM': 'MDM',
    'MDM 마스터 관리': 'MDM 主数据管理',
    '기준정보 (MDM)': '主数据 (MDM)',
    '서비스 요청': '服务请求',
    '고객 클레임': '客户投诉',
    '영업 분석': '销售分析',
    '환율': '汇率',
    '파트너': '合作伙伴',
    '영업일보': '销售日报',
    '영업': '销售',
    '서비스': '服务',
    '분석': '分析',
    '기준정보': '基础数据',
    'Lead 관리': '潜在客户管理',
    'Opportunity 파이프라인': '商机管道',
    '월별 물량 전망': '月度销量预测',
    '고객 정보·타임라인': '客户与时间轴',
    '파트너 Deal·견적': '合作伙伴交易与报价',
    '서비스 요청·SLA': '服务请求与SLA',
    '고객 클레임·QMS 이관': '投诉与QMS转移',
    '영업 분석·AI 제안': '销售分析与AI建议',
    '환율 관리': '汇率管理',
    '영업일보 작성·검토': '销售日报与审批',
    '등록된 데이터가 없습니다': '暂无数据',
    '작업': '操作',
    '취소': '取消',
    '사용자 가이드': '用户指南',
    '저장': '保存',
    '테이블': '列表',
    '칸반 보드': '看板',
    '인쇄': '打印',
  },
  es: {
    'Lead': 'Prospectos',
    '대시보드': 'Panel',
    '통합 대시보드': 'Panel Integrado',
    'Opportunity': 'Oportunidades',
    '물량 전망': 'Pronóstico',
    '고객 정보': 'MDM',
    'MDM': 'MDM',
    'MDM 마스터 관리': 'Gestión MDM',
    '기준정보 (MDM)': 'Datos Maestros (MDM)',
    '서비스 요청': 'Solicitudes',
    '고객 클레임': 'Reclamos',
    '영업 분석': 'Análisis',
    '환율': 'Tipo de cambio',
    '파트너': 'Socios',
    '영업일보': 'Informe diario',
    '영업': 'Ventas',
    '서비스': 'Servicio',
    '분석': 'Análisis',
    '기준정보': 'Datos maestros',
    'Lead 관리': 'Gestión de Leads',
    'Opportunity 파이프라인': 'Pipeline de Ventas',
    '월별 물량 전망': 'Pronóstico Mensual',
    '고객 정보·타임라인': 'Contactos y Cronología',
    '파트너 Deal·견적': 'Acuerdos y Cotizaciones',
    '서비스 요청·SLA': 'Solicitudes y SLA',
    '고객 클레임·QMS 이관': 'Reclamos y QMS',
    '영업 분석·AI 제안': 'Análisis e IA',
    '환율 관리': 'Gestión de Divisas',
    '영업일보 작성·검토': 'Informe Diario y Aprobación',
    '등록된 데이터가 없습니다': 'Sin registros',
    '작업': 'Acciones',
    '취소': 'Cancelar',
    '사용자 가이드': 'Guía de usuario',
    '저장': 'Guardar',
    '테이블': 'Tabla',
    '칸반 보드': 'Kanban',
    '인쇄': 'Imprimir',
  },
};

export function getLang() {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    return SUPPORTED.includes(v) ? v : 'ko';
  } catch {
    return 'ko';
  }
}

export function setLang(lang) {
  const next = SUPPORTED.includes(lang) ? lang : 'ko';
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // ignore storage errors
  }
  return next;
}

export function t(ko) {
  const lang = getLang();
  if (lang === 'ko') return ko;
  return DICT[lang]?.[ko] || ko;
}

export function applyStaticI18n(root = document) {
  const lang = getLang();
  document.documentElement.lang = lang;
  root.querySelectorAll('[data-i18n]').forEach((node) => {
    if (!node.dataset.i18nKo) node.dataset.i18nKo = node.textContent.trim();
    node.textContent = lang === 'ko' ? node.dataset.i18nKo : (DICT[lang]?.[node.dataset.i18nKo] || node.dataset.i18nKo);
  });
  const sel = document.getElementById('lang-select');
  if (sel) sel.value = lang;
}
