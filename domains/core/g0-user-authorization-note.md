# AX-CRM G0 사용자 승인 노트

## 승인 근거

사용자는 2026-07-19 AX-Platform 기반 AX-CRM 구축계획의 구현을 명시적으로 요청했다.

이후 Claude의 토큰 리프레시 대기 기간에는 사용자 승인을 전제로 요청 노트를 남기고 G0~G3 개발을 진행하도록 명시적으로 지시했다.

## 사용자 확정 방향

- 균형형 Sales·Service CRM.
- 내부 기록과 수신 API 중심.
- ERP가 정식 고객·가격·견적·수주·청구 소유.
- CRM이 Claim 접수, QMS가 품질조사·NCR·CAPA·8D 소유.
- Backend 우선 2단계 릴리스.
- Human-in-the-loop 보조형 AI.

## 권한 해석

현재 요청을 권한 우선순위 1의 G0~G3 임시 착수 승인으로 적용한다. Claude·EA 추인과 Owner 계약 승인은 제거하지 않고 Governance Debt로 유지한다. 중앙 Package와 다른 시스템은 수정하지 않으며 미승인 외부 계약은 Mock·Shadow Adapter까지만 구현한다.

## 임시 구현 정책

- 개인정보 Hard Delete와 Export API를 제공하지 않는다. `retentionUntil`과 `legalHold`만 준비하고 운영 보존기간 적용은 Claude·EA·책임자 승인 후 활성화한다.
- 조회는 `crm:viewer`, 일반 쓰기는 `crm:operator` 이상을 기본으로 한다.
- 영업 종료·ERP Handoff는 `crm:sales-manager`, Claim QMS 인계·종결은 `crm:service-manager` 또는 `crm:quality-liaison` 역할로 분리한다.
- 외부 ERP·QMS 계약은 Mock·Shadow Mode만 허용하고 실 전송은 설정 검증으로 차단한다.
- AI는 Mock Insight 생성과 수락·거절 증적만 구현하며 자동 상태 변경을 금지한다.
