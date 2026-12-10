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
}
