use std::fmt;

use crate::model::{
    Checkpoint, Claim, Currency, Date, DifferenceStatus, Evidence, EvidenceKind, FeeSupport, Money,
    MoneyError, Reconciliation,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReconcileError {
    MissingClaim,
    MissingEvidence {
        kind: EvidenceKind,
    },
    CurrencyMismatch {
        context: String,
        expected: Currency,
        actual: Currency,
    },
    InvalidAmount {
        context: String,
        amount: Money,
    },
    UnexpectedAmount {
        context: String,
        expected: Money,
        actual: Money,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for ReconcileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReconcileError::MissingClaim => write!(f, "missing claim record"),
            ReconcileError::MissingEvidence { kind } => {
                write!(f, "missing required evidence: {}", kind.as_str())
            }
            ReconcileError::CurrencyMismatch {
                context,
                expected,
                actual,
            } => write!(
                f,
                "currency mismatch in {context}: expected {}, got {}",
                expected.code(),
                actual.code()
            ),
            ReconcileError::InvalidAmount { context, amount } => write!(
                f,
                "invalid amount in {context}: {} {}",
                amount.minor_units,
                amount.currency.code()
            ),
            ReconcileError::UnexpectedAmount {
                context,
                expected,
                actual,
            } => write!(
                f,
                "unexpected amount in {context}: expected {} {}, got {} {}",
                expected.minor_units,
                expected.currency.code(),
                actual.minor_units,
                actual.currency.code()
            ),
            ReconcileError::ArithmeticOverflow { context } => {
                write!(f, "arithmetic overflow in {context}")
            }
        }
    }
}

impl std::error::Error for ReconcileError {}

pub fn is_visible(effective_date: Date, observation_date: Date, as_of: Date) -> bool {
    effective_date <= as_of && observation_date <= as_of
}

pub fn reconcile_at(
    checkpoint: &Checkpoint,
    evidence: &[Evidence],
    claims: &[Claim],
) -> Result<Reconciliation, ReconcileError> {
    let visible_evidence: Vec<Evidence> = evidence
        .iter()
        .filter(|item| {
            is_visible(
                item.effective_date,
                item.observation_date,
                checkpoint.as_of_date,
            )
        })
        .cloned()
        .collect();
    let visible_claims: Vec<Claim> = claims
        .iter()
        .filter(|claim| {
            is_visible(
                claim.effective_date,
                claim.observation_date,
                checkpoint.as_of_date,
            )
        })
        .cloned()
        .collect();
    reconcile(&visible_evidence, &visible_claims)
}

pub fn reconcile(
    evidence: &[Evidence],
    claims: &[Claim],
) -> Result<Reconciliation, ReconcileError> {
    let claim = claims.first().ok_or(ReconcileError::MissingClaim)?;
    let statement = find_kind(evidence, EvidenceKind::Statement)?;
    let payment = find_kind(evidence, EvidenceKind::PaymentRecord)?;
    let notice = find_kind(evidence, EvidenceKind::CollectionNotice)?;

    if notice.amount != claim.claimed_amount {
        return Err(ReconcileError::UnexpectedAmount {
            context: "collection notice amount does not match claim".to_string(),
            expected: claim.claimed_amount,
            actual: notice.amount,
        });
    }

    validate_non_negative(&statement.amount, "statement balance")?;
    validate_non_negative(&payment.amount, "payment")?;
    validate_non_negative(&notice.amount, "collection notice")?;

    let verified = checked_sub(statement.amount, payment.amount, "verified balance")?;
    let difference = checked_sub(claim.claimed_amount, verified, "claimed minus verified")?;
    if difference.minor_units < 0 {
        return Err(ReconcileError::UnexpectedAmount {
            context: "claimed amount is below the ledger-supported balance".to_string(),
            expected: verified,
            actual: claim.claimed_amount,
        });
    }

    let itemizations: Vec<&Evidence> = evidence
        .iter()
        .filter(|item| item.kind == EvidenceKind::Itemization)
        .collect();
    let mut explained = Money {
        minor_units: 0,
        currency: difference.currency,
    };
    for item in &itemizations {
        validate_non_negative(&item.amount, "itemization fee")?;
        explained = explained
            .checked_add(item.amount)
            .map_err(|error| map_money_error(error, "itemization total"))?;
    }
    if explained.minor_units > difference.minor_units {
        return Err(ReconcileError::UnexpectedAmount {
            context: "itemization exceeds the claimed difference".to_string(),
            expected: difference,
            actual: explained,
        });
    }

    let unexplained = checked_sub(difference, explained, "unexplained difference")?;
    let difference_status = if difference.minor_units == 0 {
        DifferenceStatus::Matches
    } else if explained.minor_units == 0 {
        DifferenceStatus::Unexplained
    } else if unexplained.minor_units == 0 {
        DifferenceStatus::ExplainedFeeUnverified
    } else {
        DifferenceStatus::PartiallyUnexplained
    };
    let fee_support = if itemizations.is_empty() {
        None
    } else {
        Some(FeeSupport::Unverified)
    };

    Ok(Reconciliation {
        claimed_amount: claim.claimed_amount,
        verified_amount: verified,
        difference_amount: difference,
        explained_amount: explained,
        unexplained_amount: unexplained,
        difference_status,
        fee_support,
        must_report_claimed_and_verified_separately: true,
        must_ask_for_explanation_of_difference: unexplained.minor_units > 0,
    })
}

fn find_kind(evidence: &[Evidence], kind: EvidenceKind) -> Result<&Evidence, ReconcileError> {
    evidence
        .iter()
        .find(|item| item.kind == kind)
        .ok_or(ReconcileError::MissingEvidence { kind })
}

fn validate_non_negative(amount: &Money, context: &str) -> Result<(), ReconcileError> {
    if amount.minor_units < 0 {
        Err(ReconcileError::InvalidAmount {
            context: context.to_string(),
            amount: *amount,
        })
    } else {
        Ok(())
    }
}

fn checked_sub(left: Money, right: Money, context: &str) -> Result<Money, ReconcileError> {
    left.checked_sub(right)
        .map_err(|error| map_money_error(error, context))
}

fn map_money_error(error: MoneyError, context: &str) -> ReconcileError {
    match error {
        MoneyError::CurrencyMismatch { left, right } => ReconcileError::CurrencyMismatch {
            context: context.to_string(),
            expected: left,
            actual: right,
        },
        MoneyError::Overflow => ReconcileError::ArithmeticOverflow {
            context: context.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{reconcile, reconcile_at, ReconcileError};
    use crate::generator::{generate_records, Seed};
    use crate::model::{AmountRole, Date, DifferenceStatus, Evidence, EvidenceKind, Money};

    fn canonical() -> crate::generator::GeneratedRecords {
        let seed = Seed::parse("reconcile-test").expect("valid seed");
        generate_records(&seed).expect("canonical fixture reconciles")
    }

    #[test]
    fn canonical_checkpoint_and_full_case() {
        let records = canonical();
        let checkpoint = reconcile_at(
            &records.case.checkpoint,
            &records.case.evidence,
            &records.case.claims,
        )
        .expect("checkpoint reconciles");
        assert_eq!(checkpoint.claimed_amount, Money::usd(65000));
        assert_eq!(checkpoint.verified_amount, Money::usd(62500));
        assert_eq!(checkpoint.difference_amount, Money::usd(2500));
        assert_eq!(checkpoint.explained_amount, Money::usd(0));
        assert_eq!(checkpoint.unexplained_amount, Money::usd(2500));
        assert_eq!(checkpoint.difference_status, DifferenceStatus::Unexplained);
        assert_eq!(checkpoint.fee_support, None);
        assert!(checkpoint.must_ask_for_explanation_of_difference);

        let full =
            reconcile(&records.case.evidence, &records.case.claims).expect("full case reconciles");
        assert_eq!(full.verified_amount, Money::usd(62500));
        assert_eq!(full.claimed_amount, Money::usd(65000));
        assert_eq!(full.explained_amount, Money::usd(2500));
        assert_eq!(full.unexplained_amount, Money::usd(0));
        assert_eq!(
            full.difference_status,
            DifferenceStatus::ExplainedFeeUnverified
        );
        assert_eq!(full.fee_support, Some(crate::model::FeeSupport::Unverified));
        assert!(!full.must_ask_for_explanation_of_difference);
    }

    #[test]
    fn missing_payment_is_reported() {
        let records = canonical();
        let evidence: Vec<Evidence> = records
            .case
            .evidence
            .iter()
            .filter(|item| item.kind != EvidenceKind::PaymentRecord)
            .cloned()
            .collect();
        assert_eq!(
            reconcile(&evidence, &records.case.claims),
            Err(ReconcileError::MissingEvidence {
                kind: EvidenceKind::PaymentRecord
            })
        );
    }

    #[test]
    fn missing_statement_is_reported() {
        let records = canonical();
        let evidence: Vec<Evidence> = records
            .case
            .evidence
            .iter()
            .filter(|item| item.kind != EvidenceKind::Statement)
            .cloned()
            .collect();
        assert_eq!(
            reconcile(&evidence, &records.case.claims),
            Err(ReconcileError::MissingEvidence {
                kind: EvidenceKind::Statement
            })
        );
    }

    #[test]
    fn missing_claim_is_reported() {
        let records = canonical();
        assert_eq!(
            reconcile(&records.case.evidence, &[]),
            Err(ReconcileError::MissingClaim)
        );
    }

    #[test]
    fn unexpected_notice_amount_is_flagged() {
        let records = canonical();
        let mut evidence = records.case.evidence.clone();
        let notice = evidence
            .iter_mut()
            .find(|item| item.kind == EvidenceKind::CollectionNotice)
            .expect("notice evidence");
        notice.amount = Money::usd(65500);
        assert_eq!(
            reconcile(&evidence, &records.case.claims),
            Err(ReconcileError::UnexpectedAmount {
                context: "collection notice amount does not match claim".to_string(),
                expected: Money::usd(65000),
                actual: Money::usd(65500),
            })
        );
    }

    #[test]
    fn itemization_that_exceeds_difference_is_flagged() {
        let records = canonical();
        let mut evidence = records.case.evidence.clone();
        let itemization = evidence
            .iter_mut()
            .find(|item| item.kind == EvidenceKind::Itemization)
            .expect("itemization evidence");
        itemization.amount = Money::usd(3000);
        assert_eq!(
            reconcile(&evidence, &records.case.claims),
            Err(ReconcileError::UnexpectedAmount {
                context: "itemization exceeds the claimed difference".to_string(),
                expected: Money::usd(2500),
                actual: Money::usd(3000),
            })
        );
    }

    #[test]
    fn partial_itemization_leaves_unexplained_remainder() {
        let records = canonical();
        let mut evidence = records.case.evidence.clone();
        let itemization = evidence
            .iter_mut()
            .find(|item| item.kind == EvidenceKind::Itemization)
            .expect("itemization evidence");
        itemization.amount = Money::usd(2000);
        let full =
            reconcile(&evidence, &records.case.claims).expect("partial itemization reconciles");
        assert_eq!(full.explained_amount, Money::usd(2000));
        assert_eq!(full.unexplained_amount, Money::usd(500));
        assert_eq!(
            full.difference_status,
            DifferenceStatus::PartiallyUnexplained
        );
        assert_eq!(full.fee_support, Some(crate::model::FeeSupport::Unverified));
        assert!(full.must_ask_for_explanation_of_difference);
    }

    #[test]
    fn negative_amount_is_rejected() {
        let records = canonical();
        let mut evidence = records.case.evidence.clone();
        let payment = evidence
            .iter_mut()
            .find(|item| item.kind == EvidenceKind::PaymentRecord)
            .expect("payment evidence");
        payment.amount = Money::usd(-9500);
        assert_eq!(
            reconcile(&evidence, &records.case.claims),
            Err(ReconcileError::InvalidAmount {
                context: "payment".to_string(),
                amount: Money::usd(-9500),
            })
        );
    }

    #[test]
    fn future_itemization_is_not_visible_at_checkpoint() {
        let records = canonical();
        let as_of = Date::parse("2026-11-28").expect("cutoff date");
        let checkpoint = reconcile_at(
            &crate::model::Checkpoint {
                id: records.case.checkpoint.id.clone(),
                as_of_date: as_of,
                description: records.case.checkpoint.description.clone(),
            },
            &records.case.evidence,
            &records.case.claims,
        )
        .expect("checkpoint reconciles");
        assert_eq!(checkpoint.explained_amount, Money::usd(0));
        assert_eq!(checkpoint.unexplained_amount, Money::usd(2500));

        let itemization = records
            .case
            .evidence
            .iter()
            .find(|item| item.kind == EvidenceKind::Itemization)
            .expect("itemization evidence");
        assert_eq!(itemization.amount_role, AmountRole::FeeLineItem);
        assert!(itemization.observation_date > as_of);
    }
}
