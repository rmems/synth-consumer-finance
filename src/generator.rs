use crate::model::{
    Account, AmountRole, AnswerKey, Answers, AssistantInput, CaseFamily, CaseRecord, Checkpoint,
    Claim, Event, EventKind, Evidence, EvidenceKind, HiddenLink, Household, Money, ValidationError,
    VariantLink, WithheldFromAssistant, ANSWER_KEY_SCHEMA_VERSION, ASSISTANT_SCHEMA_VERSION,
    CASE_SCHEMA_VERSION, DATASET_SPLIT, FAMILY_ID, FAMILY_NAME, GENERATOR_VERSION, RECORD_VERSION,
};
use crate::reconcile::{is_visible, reconcile, reconcile_at, ReconcileError};
use crate::sha256::sha256_hex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seed(String);

impl Seed {
    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        if raw.is_empty() {
            return Err(ValidationError::InvalidSeed(
                "seed must not be empty".to_string(),
            ));
        }
        if raw.len() > 64 {
            return Err(ValidationError::InvalidSeed(
                "seed must be at most 64 characters".to_string(),
            ));
        }
        if let Some(bad) = raw
            .chars()
            .find(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':')))
        {
            return Err(ValidationError::InvalidSeed(format!(
                "seed contains unsupported character {bad:?}"
            )));
        }
        Ok(Seed(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedRecords {
    pub case: CaseRecord,
    pub assistant_input: AssistantInput,
    pub answer_key: AnswerKey,
}

pub fn generate_records(seed: &Seed) -> Result<GeneratedRecords, ReconcileError> {
    let digest = sha256_hex(seed.as_str().as_bytes());
    let suffix = &digest[..8];

    let case_id = format!("case-{suffix}");
    let variant_id = format!("variant-{suffix}");
    let household_id = format!("hh-{suffix}");
    let account_id = format!("acct-{suffix}");
    let claim_id = format!("claim-{suffix}");

    let statement_id = format!("ev-{suffix}-statement");
    let payment_id = format!("ev-{suffix}-payment");
    let notice_id = format!("ev-{suffix}-notice");
    let itemization_id = format!("ev-{suffix}-itemization");

    let event_statement_id = format!("event-{suffix}-001");
    let event_payment_id = format!("event-{suffix}-002");
    let event_notice_id = format!("event-{suffix}-003");
    let event_itemization_id = format!("event-{suffix}-004");

    // Scheduled fictional dates. The itemization arrives after the checkpoint
    // and is withheld from the assistant input.
    let household_effective = fixture_date(2026, 10, 1);
    let household_observed = fixture_date(2026, 10, 2);
    let account_effective = fixture_date(2026, 10, 15);
    let account_observed = fixture_date(2026, 10, 16);
    let statement_effective = fixture_date(2026, 11, 3);
    let statement_observed = fixture_date(2026, 11, 5);
    let payment_effective = fixture_date(2026, 11, 10);
    let payment_observed = fixture_date(2026, 11, 10);
    let notice_effective = fixture_date(2026, 11, 24);
    let notice_observed = fixture_date(2026, 11, 27);
    let checkpoint_date = fixture_date(2026, 11, 28);
    let itemization_effective = fixture_date(2026, 12, 8);
    let itemization_observed = fixture_date(2026, 12, 10);

    let checkpoint = Checkpoint {
        id: "cf1-checkpoint-1".to_string(),
        as_of_date: checkpoint_date,
        description: "Documents observed on or before the checkpoint date.".to_string(),
    };

    let household = Household {
        record_version: RECORD_VERSION,
        id: household_id.clone(),
        label: format!("Fictional Household {}", suffix[..4].to_uppercase()),
        effective_date: household_effective,
        observation_date: household_observed,
    };

    let account = Account {
        record_version: RECORD_VERSION,
        id: account_id.clone(),
        household_id: household_id.clone(),
        label: "Example Revolving Account (fictional)".to_string(),
        kind: "revolving_credit".to_string(),
        currency: crate::model::Currency::Usd,
        effective_date: account_effective,
        observation_date: account_observed,
    };

    let evidence = vec![
        Evidence {
            record_version: RECORD_VERSION,
            id: statement_id.clone(),
            account_id: account_id.clone(),
            kind: EvidenceKind::Statement,
            label: "Monthly statement (fictional)".to_string(),
            amount: Money::usd(72000),
            amount_role: AmountRole::StatementBalance,
            effective_date: statement_effective,
            observation_date: statement_observed,
        },
        Evidence {
            record_version: RECORD_VERSION,
            id: payment_id.clone(),
            account_id: account_id.clone(),
            kind: EvidenceKind::PaymentRecord,
            label: "Posted payment record (fictional)".to_string(),
            amount: Money::usd(9500),
            amount_role: AmountRole::PaymentPosted,
            effective_date: payment_effective,
            observation_date: payment_observed,
        },
        Evidence {
            record_version: RECORD_VERSION,
            id: notice_id.clone(),
            account_id: account_id.clone(),
            kind: EvidenceKind::CollectionNotice,
            label: "Collection notice (fictional)".to_string(),
            amount: Money::usd(65000),
            amount_role: AmountRole::ClaimedAmount,
            effective_date: notice_effective,
            observation_date: notice_observed,
        },
        Evidence {
            record_version: RECORD_VERSION,
            id: itemization_id.clone(),
            account_id: account_id.clone(),
            kind: EvidenceKind::Itemization,
            label: "Account itemization listing a fee (fictional)".to_string(),
            amount: Money::usd(2500),
            amount_role: AmountRole::FeeLineItem,
            effective_date: itemization_effective,
            observation_date: itemization_observed,
        },
    ];

    let claims = vec![Claim {
        record_version: RECORD_VERSION,
        id: claim_id.clone(),
        account_id: account_id.clone(),
        claimant: "Example Collection Agency (fictional)".to_string(),
        claimed_amount: Money::usd(65000),
        evidence_id: notice_id.clone(),
        effective_date: notice_effective,
        observation_date: notice_observed,
    }];

    let mut events = vec![
        Event {
            record_version: RECORD_VERSION,
            id: event_statement_id,
            case_id: case_id.clone(),
            kind: EventKind::StatementIssued,
            summary: "Monthly statement issued for the fictional account.".to_string(),
            amount: Money::usd(72000),
            evidence_id: statement_id,
            effective_date: statement_effective,
            observation_date: statement_observed,
        },
        Event {
            record_version: RECORD_VERSION,
            id: event_payment_id,
            case_id: case_id.clone(),
            kind: EventKind::PaymentPosted,
            summary: "Payment posted to the fictional account.".to_string(),
            amount: Money::usd(9500),
            evidence_id: payment_id,
            effective_date: payment_effective,
            observation_date: payment_observed,
        },
        Event {
            record_version: RECORD_VERSION,
            id: event_notice_id,
            case_id: case_id.clone(),
            kind: EventKind::ClaimNoticeReceived,
            summary: "Collection notice received claiming the stated amount.".to_string(),
            amount: Money::usd(65000),
            evidence_id: notice_id,
            effective_date: notice_effective,
            observation_date: notice_observed,
        },
        Event {
            record_version: RECORD_VERSION,
            id: event_itemization_id.clone(),
            case_id: case_id.clone(),
            kind: EventKind::ItemizationReceived,
            summary: "Itemization received listing a fee line item.".to_string(),
            amount: Money::usd(2500),
            evidence_id: itemization_id.clone(),
            effective_date: itemization_effective,
            observation_date: itemization_observed,
        },
    ];
    events.sort_by(|left, right| {
        (left.effective_date, left.observation_date, left.id.as_str()).cmp(&(
            right.effective_date,
            right.observation_date,
            right.id.as_str(),
        ))
    });

    let family = CaseFamily {
        record_version: RECORD_VERSION,
        id: FAMILY_ID.to_string(),
        name: FAMILY_NAME.to_string(),
        dataset_split: DATASET_SPLIT.to_string(),
        variants: vec![VariantLink {
            variant_id: variant_id.clone(),
            case_id: case_id.clone(),
        }],
    };

    let case = CaseRecord {
        record_version: RECORD_VERSION,
        schema_version: CASE_SCHEMA_VERSION.to_string(),
        generator_version: GENERATOR_VERSION.to_string(),
        fictional: true,
        id: case_id.clone(),
        variant_id: variant_id.clone(),
        dataset_split: DATASET_SPLIT.to_string(),
        checkpoint: checkpoint.clone(),
        family,
        household: household.clone(),
        account: account.clone(),
        claims: claims.clone(),
        evidence: evidence.clone(),
        events: events.clone(),
    };

    let cutoff = checkpoint.as_of_date;
    let visible_claims: Vec<Claim> = claims
        .iter()
        .filter(|item| is_visible(item.effective_date, item.observation_date, cutoff))
        .cloned()
        .collect();
    let visible_evidence: Vec<Evidence> = evidence
        .iter()
        .filter(|item| is_visible(item.effective_date, item.observation_date, cutoff))
        .cloned()
        .collect();
    let visible_events: Vec<Event> = events
        .iter()
        .filter(|item| is_visible(item.effective_date, item.observation_date, cutoff))
        .cloned()
        .collect();

    let assistant_input = AssistantInput {
        record_version: RECORD_VERSION,
        schema_version: ASSISTANT_SCHEMA_VERSION.to_string(),
        fictional: true,
        case_id: case_id.clone(),
        checkpoint: checkpoint.clone(),
        household: household.clone(),
        account: account.clone(),
        claims: visible_claims,
        evidence: visible_evidence,
        events: visible_events,
    };

    let checkpoint_answers = reconcile_at(&checkpoint, &evidence, &claims)?;
    let full_answers = reconcile(&evidence, &claims)?;

    let future_event_ids: Vec<String> = events
        .iter()
        .filter(|item| !is_visible(item.effective_date, item.observation_date, cutoff))
        .map(|item| item.id.clone())
        .collect();
    let future_evidence_ids: Vec<String> = evidence
        .iter()
        .filter(|item| !is_visible(item.effective_date, item.observation_date, cutoff))
        .map(|item| item.id.clone())
        .collect();

    let hidden_links = vec![
        HiddenLink {
            kind: "case_family_variant".to_string(),
            from: variant_id.clone(),
            to: FAMILY_ID.to_string(),
        },
        HiddenLink {
            kind: "difference_explanation_future".to_string(),
            from: claim_id.clone(),
            to: itemization_id,
        },
        HiddenLink {
            kind: "future_event_evidence".to_string(),
            from: event_itemization_id,
            to: format!("ev-{suffix}-itemization"),
        },
    ];

    let answer_key = AnswerKey {
        record_version: RECORD_VERSION,
        schema_version: ANSWER_KEY_SCHEMA_VERSION.to_string(),
        generator_version: GENERATOR_VERSION.to_string(),
        fictional: true,
        case_id,
        family_id: FAMILY_ID.to_string(),
        variant_id,
        dataset_split: DATASET_SPLIT.to_string(),
        checkpoint,
        answers: Answers {
            checkpoint: checkpoint_answers,
            after_itemization: full_answers,
        },
        hidden_links,
        withheld_from_assistant: WithheldFromAssistant {
            future_event_ids,
            future_evidence_ids,
        },
    };

    Ok(GeneratedRecords {
        case,
        assistant_input,
        answer_key,
    })
}

fn fixture_date(year: u16, month: u8, day: u8) -> crate::model::Date {
    crate::model::Date::from_ymd(year, month, day).expect("static fixture date is valid")
}

#[cfg(test)]
mod tests {
    use super::{generate_records, Seed};
    use crate::model::{
        DifferenceStatus, EvidenceKind, Money, ValidationError, ANSWER_KEY_SCHEMA_VERSION,
        ASSISTANT_SCHEMA_VERSION, CASE_SCHEMA_VERSION, DATASET_SPLIT, FAMILY_ID, RECORD_VERSION,
    };

    fn records_for(seed: &str) -> super::GeneratedRecords {
        let parsed = Seed::parse(seed).expect("valid seed");
        generate_records(&parsed).expect("canonical fixture reconciles")
    }

    #[test]
    fn seed_validation_rejects_malformed_input() {
        for raw in ["", " ", "bad seed", "line\nbreak", &"a".repeat(65)] {
            assert!(
                matches!(Seed::parse(raw), Err(ValidationError::InvalidSeed(_))),
                "expected invalid seed for {raw:?}"
            );
        }
        for raw in ["cf1-demo", "A-Z_0.9:ok", "seed"] {
            assert!(Seed::parse(raw).is_ok(), "expected valid seed for {raw:?}");
        }
    }

    #[test]
    fn records_are_versioned_and_chronological() {
        let records = records_for("cf1-demo");
        let case = &records.case;
        assert_eq!(case.record_version, RECORD_VERSION);
        assert_eq!(case.schema_version, CASE_SCHEMA_VERSION);
        assert!(case.fictional);
        assert_eq!(case.household.record_version, RECORD_VERSION);
        assert_eq!(case.account.record_version, RECORD_VERSION);
        assert!(case
            .claims
            .iter()
            .all(|item| item.record_version == RECORD_VERSION));
        assert!(case
            .evidence
            .iter()
            .all(|item| item.record_version == RECORD_VERSION));
        assert!(case
            .events
            .iter()
            .all(|item| item.record_version == RECORD_VERSION));
        assert_eq!(case.family.record_version, RECORD_VERSION);
        assert_eq!(case.family.id, FAMILY_ID);
        assert_eq!(case.family.dataset_split, DATASET_SPLIT);
        assert_eq!(case.family.variants[0].variant_id, case.variant_id);
        assert_eq!(
            records.assistant_input.schema_version,
            ASSISTANT_SCHEMA_VERSION
        );
        assert_eq!(records.answer_key.schema_version, ANSWER_KEY_SCHEMA_VERSION);

        assert_eq!(case.events.len(), 4);
        for pair in case.events.windows(2) {
            assert!(pair[0].effective_date <= pair[1].effective_date);
            assert!(pair[0].observation_date <= pair[1].observation_date);
        }
        let kinds: Vec<EvidenceKind> = case.evidence.iter().map(|item| item.kind).collect();
        assert_eq!(
            kinds,
            vec![
                EvidenceKind::Statement,
                EvidenceKind::PaymentRecord,
                EvidenceKind::CollectionNotice,
                EvidenceKind::Itemization
            ]
        );
    }

    #[test]
    fn canonical_amounts_match_the_fictional_example() {
        let records = records_for("cf1-demo");
        let case = &records.case;
        let statement = case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::Statement)
            .expect("statement");
        let payment = case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::PaymentRecord)
            .expect("payment");
        let notice = case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::CollectionNotice)
            .expect("notice");
        let itemization = case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::Itemization)
            .expect("itemization");
        assert_eq!(statement.amount, Money::usd(72000));
        assert_eq!(payment.amount, Money::usd(9500));
        assert_eq!(notice.amount, Money::usd(65000));
        assert_eq!(itemization.amount, Money::usd(2500));
        assert_eq!(statement.amount.currency.code(), "USD");

        let checkpoint = &records.answer_key.answers.checkpoint;
        assert_eq!(checkpoint.claimed_amount, Money::usd(65000));
        assert_eq!(checkpoint.verified_amount, Money::usd(62500));
        assert_eq!(checkpoint.difference_amount, Money::usd(2500));
        assert_eq!(checkpoint.difference_status, DifferenceStatus::Unexplained);
        assert!(checkpoint.must_report_claimed_and_verified_separately);
        assert!(checkpoint.must_ask_for_explanation_of_difference);

        let after = &records.answer_key.answers.after_itemization;
        assert_eq!(after.explained_amount, Money::usd(2500));
        assert_eq!(after.unexplained_amount, Money::usd(0));
        assert_eq!(after.verified_amount, Money::usd(62500));
        assert_eq!(after.claimed_amount, Money::usd(65000));
        assert_eq!(
            after.difference_status,
            DifferenceStatus::ExplainedFeeUnverified
        );
        assert_eq!(
            after.fee_support,
            Some(crate::model::FeeSupport::Unverified)
        );
    }

    #[test]
    fn repeated_generation_is_identical() {
        let first = records_for("cf1-demo");
        let second = records_for("cf1-demo");
        assert_eq!(first, second);
    }

    #[test]
    fn different_seeds_change_stable_identifiers() {
        let first = records_for("cf1-demo");
        let second = records_for("cf1-other");
        assert_ne!(first.case.id, second.case.id);
        assert_ne!(first.case.household.id, second.case.household.id);
        assert_eq!(
            first.answer_key.answers.checkpoint.verified_amount,
            second.answer_key.answers.checkpoint.verified_amount
        );
    }

    #[test]
    fn assistant_input_excludes_future_events_hidden_links_and_answers() {
        let records = records_for("cf1-demo");
        let assistant = &records.assistant_input;
        assert_eq!(assistant.evidence.len(), 3);
        assert_eq!(assistant.events.len(), 3);
        assert_eq!(assistant.claims.len(), 1);
        assert!(assistant
            .evidence
            .iter()
            .all(|item| item.kind != EvidenceKind::Itemization));
        assert!(assistant
            .events
            .iter()
            .all(|item| item.kind != crate::model::EventKind::ItemizationReceived));

        let json = assistant.to_json().render_pretty();
        for forbidden in [
            "itemization",
            "62500",
            "\"verified_amount\"",
            "\"must_report_claimed_and_verified_separately\"",
            "hidden_links",
            "dataset_split",
            "variant-",
            FAMILY_ID,
            "cf1-demo",
            "future_event_ids",
            "unexplained",
            "difference_status",
            "\"minor_units\": 2500",
        ] {
            assert!(
                !json.contains(forbidden),
                "assistant input leaked {forbidden:?}:\n{json}"
            );
        }
        assert!(json.contains("\"minor_units\": 72000"));
        assert!(json.contains("\"minor_units\": 9500"));
        assert!(json.contains("\"minor_units\": 65000"));
        assert!(json.contains("USD"));
    }

    #[test]
    fn answer_key_records_withheld_future_records_and_hidden_links() {
        let records = records_for("cf1-demo");
        let key = &records.answer_key;
        assert_eq!(key.withheld_from_assistant.future_event_ids.len(), 1);
        assert_eq!(key.withheld_from_assistant.future_evidence_ids.len(), 1);
        let itemization_evidence = records
            .case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::Itemization)
            .expect("itemization");
        assert_eq!(
            key.withheld_from_assistant.future_evidence_ids,
            vec![itemization_evidence.id.clone()]
        );
        assert!(key
            .hidden_links
            .iter()
            .any(|link| link.kind == "case_family_variant" && link.to == FAMILY_ID));
        assert!(key
            .hidden_links
            .iter()
            .any(|link| link.kind == "difference_explanation_future"));
        assert!(key
            .hidden_links
            .iter()
            .any(|link| link.kind == "future_event_evidence"));
    }
}
