// CRM 상태전이와 Handoff·SLA·AI 불변식을 순수 정책으로 검증한다 (NestJS crm.policy.ts 1:1 이식).

pub type Table = &'static [(&'static str, &'static [&'static str])];

pub const LEAD: Table = &[
    ("NEW", &["QUALIFYING", "DISQUALIFIED"]),
    ("QUALIFYING", &["QUALIFIED", "DISQUALIFIED"]),
    ("QUALIFIED", &["CONVERTED"]),
    ("CONVERTED", &[]),
    ("DISQUALIFIED", &[]),
];
pub const OPPORTUNITY: Table = &[
    ("OPEN", &["DISCOVERY", "LOST"]),
    ("DISCOVERY", &["PROPOSAL", "LOST"]),
    ("PROPOSAL", &["NEGOTIATION", "LOST"]),
    ("NEGOTIATION", &["WON", "LOST"]),
    ("WON", &[]),
    ("LOST", &[]),
];
pub const SERVICE: Table = &[
    ("NEW", &["TRIAGED"]),
    ("TRIAGED", &["IN_PROGRESS"]),
    ("IN_PROGRESS", &["WAITING_CUSTOMER", "RESOLVED"]),
    ("WAITING_CUSTOMER", &["IN_PROGRESS", "RESOLVED"]),
    ("RESOLVED", &["CLOSED"]),
    ("CLOSED", &[]),
];
pub const CLAIM: Table = &[
    ("RECEIVED", &["TRIAGED", "REFERRED_TO_QMS"]),
    ("TRIAGED", &["REFERRED_TO_QMS"]),
    ("REFERRED_TO_QMS", &["RESPONSE_READY"]),
    ("RESPONSE_READY", &["CLOSED"]),
    ("CLOSED", &[]),
];

pub fn can_transition(table: Table, from: &str, to: &str) -> bool {
    table.iter().find(|(s, _)| *s == from).is_some_and(|(_, next)| next.contains(&to))
}

/// 우선순위별 (응답, 해결) SLA 시간.
pub fn sla_hours(priority: &str) -> Option<(i64, i64)> {
    match priority {
        "LOW" => Some((24, 120)),
        "NORMAL" => Some((8, 72)),
        "HIGH" => Some((4, 24)),
        "CRITICAL" => Some((1, 8)),
        _ => None,
    }
}

pub fn assert_handoff(stage: &str, erp_customer_id: Option<&str>, status: &str) -> Option<&'static str> {
    if stage != "WON" {
        return Some("Opportunity must be WON before ERP handoff");
    }
    if erp_customer_id.is_none_or(str::is_empty) {
        return Some("ERP Customer ID is required before handoff");
    }
    if status != "NOT_REQUESTED" && status != "REJECTED" {
        return Some("Handoff is already active or completed");
    }
    None
}

pub const PIPELINES: &[&str] = &["STANDARD", "ENTERPRISE_OEM", "CHANNEL", "PROCUREMENT"];

/// 멀티 파이프라인 유형별 단계 라벨을 반환한다. 상태 전이는 공통 OpportunityStage 정본을 사용한다.
pub fn pipeline_metadata() -> serde_json::Value {
    serde_json::json!([
        {
            "code": "STANDARD",
            "nameKo": "표준 영업",
            "nameEn": "Standard Sales",
            "stages": [
                { "code": "OPEN", "labelKo": "오픈", "labelEn": "Open" },
                { "code": "DISCOVERY", "labelKo": "탐색", "labelEn": "Discovery" },
                { "code": "PROPOSAL", "labelKo": "제안", "labelEn": "Proposal" },
                { "code": "NEGOTIATION", "labelKo": "협상", "labelEn": "Negotiation" },
                { "code": "WON", "labelKo": "수주", "labelEn": "Won" },
                { "code": "LOST", "labelKo": "실주", "labelEn": "Lost" }
            ]
        },
        {
            "code": "ENTERPRISE_OEM",
            "nameKo": "대기업 OEM/ODM",
            "nameEn": "Enterprise OEM/ODM",
            "stages": [
                { "code": "OPEN", "labelKo": "접수/사양 검토", "labelEn": "Specification" },
                { "code": "DISCOVERY", "labelKo": "샘플 제출", "labelEn": "Sample Submission" },
                { "code": "PROPOSAL", "labelKo": "승인원 심사", "labelEn": "Approval Review" },
                { "code": "NEGOTIATION", "labelKo": "초도양산 협의", "labelEn": "Pilot Production" },
                { "code": "WON", "labelKo": "본수주", "labelEn": "Mass Production Order" },
                { "code": "LOST", "labelKo": "실주", "labelEn": "Lost" }
            ]
        },
        {
            "code": "CHANNEL",
            "nameKo": "채널/리셀러",
            "nameEn": "Channel/Reseller",
            "stages": [
                { "code": "OPEN", "labelKo": "문의", "labelEn": "Inquiry" },
                { "code": "DISCOVERY", "labelKo": "데모/검토", "labelEn": "Demo & Review" },
                { "code": "PROPOSAL", "labelKo": "견적", "labelEn": "Quotation" },
                { "code": "NEGOTIATION", "labelKo": "대리점 계약", "labelEn": "Partner Agreement" },
                { "code": "WON", "labelKo": "발주", "labelEn": "Order Placed" },
                { "code": "LOST", "labelKo": "실주", "labelEn": "Lost" }
            ]
        },
        {
            "code": "PROCUREMENT",
            "nameKo": "공공/조달",
            "nameEn": "Public Procurement",
            "stages": [
                { "code": "OPEN", "labelKo": "공고 확인", "labelEn": "Notice Review" },
                { "code": "DISCOVERY", "labelKo": "규격 검토", "labelEn": "Spec Check" },
                { "code": "PROPOSAL", "labelKo": "입찰 제출", "labelEn": "Bid Submitted" },
                { "code": "NEGOTIATION", "labelKo": "적격심사", "labelEn": "Qualification" },
                { "code": "WON", "labelKo": "낙찰", "labelEn": "Awarded" },
                { "code": "LOST", "labelKo": "유찰", "labelEn": "Failed Bid" }
            ]
        }
    ])
}

pub fn insight_decision(current: &str, next: &str) -> bool {
    current == "PROPOSED" && (next == "ACCEPTED" || next == "REJECTED")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lead_transitions() {
        assert!(can_transition(LEAD, "NEW", "QUALIFYING"));
        assert!(can_transition(LEAD, "QUALIFIED", "CONVERTED"));
        assert!(!can_transition(LEAD, "NEW", "CONVERTED"));
        assert!(!can_transition(LEAD, "CONVERTED", "NEW"));
        assert!(!can_transition(LEAD, "UNKNOWN", "NEW"));
    }

    #[test]
    fn opportunity_and_service_transitions() {
        assert!(can_transition(OPPORTUNITY, "NEGOTIATION", "WON"));
        assert!(!can_transition(OPPORTUNITY, "OPEN", "WON"));
        assert!(can_transition(SERVICE, "WAITING_CUSTOMER", "IN_PROGRESS"));
        assert!(!can_transition(SERVICE, "NEW", "RESOLVED"));
        assert!(can_transition(CLAIM, "RECEIVED", "REFERRED_TO_QMS"));
        assert!(!can_transition(CLAIM, "REFERRED_TO_QMS", "CLOSED"));
    }

    #[test]
    fn sla_and_handoff() {
        assert_eq!(sla_hours("CRITICAL"), Some((1, 8)));
        assert_eq!(sla_hours("x"), None);
        assert!(assert_handoff("PROPOSAL", Some("c"), "NOT_REQUESTED").is_some());
        assert!(assert_handoff("WON", None, "NOT_REQUESTED").is_some());
        assert!(assert_handoff("WON", Some("c"), "PENDING").is_some());
        assert!(assert_handoff("WON", Some("c"), "REJECTED").is_none());
        assert!(insight_decision("PROPOSED", "ACCEPTED"));
        assert!(!insight_decision("ACCEPTED", "REJECTED"));
    }

    // NestJS tests/crm-policy.test.mjs 중 아직 이식되지 않은 케이스.
    #[test]
    fn nestjs_policy_cases() {
        assert!(!can_transition(LEAD, "CONVERTED", "QUALIFYING"));
        assert!(!can_transition(OPPORTUNITY, "WON", "PROPOSAL"));
        assert!(can_transition(CLAIM, "REFERRED_TO_QMS", "RESPONSE_READY"));
        assert_eq!(sla_hours("LOW"), Some((24, 120)));
        assert!(assert_handoff("NEGOTIATION", Some("customer"), "NOT_REQUESTED").is_some_and(|m| m.contains("WON")));
        assert!(assert_handoff("WON", None, "NOT_REQUESTED").is_some_and(|m| m.contains("Customer")));
        assert!(assert_handoff("WON", Some("customer"), "PENDING").is_some_and(|m| m.contains("already")));
        assert!(assert_handoff("WON", Some("customer"), "NOT_REQUESTED").is_none());
    }

    #[test]
    fn pipeline_metadata_covers_all_types() {
        let meta = pipeline_metadata();
        let arr = meta.as_array().unwrap();
        assert_eq!(arr.len(), PIPELINES.len());
        for p in arr {
            let code = p["code"].as_str().unwrap();
            assert!(PIPELINES.contains(&code));
            assert_eq!(p["stages"].as_array().unwrap().len(), 6);
        }
    }
}
