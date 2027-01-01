use std::fmt;

use crate::json::{kv, Json};

pub const RECORD_VERSION: u32 = 1;
pub const CASE_SCHEMA_VERSION: &str = "cf.case/v1";
pub const ASSISTANT_SCHEMA_VERSION: &str = "cf.assistant_input/v1";
pub const ANSWER_KEY_SCHEMA_VERSION: &str = "cf.answer_key/v1";
pub const MANIFEST_SCHEMA_VERSION: &str = "cf.manifest/v1";
pub const BATCH_MANIFEST_SCHEMA_VERSION: &str = "cf.batch_manifest/v1";
pub const GENERATION_INPUT_SCHEMA_VERSION: &str = "cf.generation_input/v1";
pub const GENERATOR_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const FAMILY_ID: &str = "family-cf1-usd-debt-balance";
pub const FAMILY_NAME: &str = "Fictional USD debt balance dispute";
pub const DATASET_SPLIT: &str = "dev";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidationError {
    InvalidDate(String),
    UnsupportedCurrency(String),
    InvalidSeed(String),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::InvalidDate(raw) => write!(f, "invalid ISO date: {raw}"),
            ValidationError::UnsupportedCurrency(raw) => {
                write!(f, "unsupported currency: {raw} (only USD is supported)")
            }
            ValidationError::InvalidSeed(message) => write!(f, "invalid seed: {message}"),
        }
    }
}

impl std::error::Error for ValidationError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoneyError {
    CurrencyMismatch { left: Currency, right: Currency },
    Overflow,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::CurrencyMismatch { left, right } => {
                write!(f, "currency mismatch: {} vs {}", left.code(), right.code())
            }
            MoneyError::Overflow => write!(f, "amount arithmetic overflow"),
        }
    }
}

impl std::error::Error for MoneyError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Currency {
    Usd,
}

impl Currency {
    pub fn code(self) -> &'static str {
        match self {
            Currency::Usd => "USD",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        match raw {
            "USD" => Ok(Currency::Usd),
            other => Err(ValidationError::UnsupportedCurrency(other.to_string())),
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.code().to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Money {
    pub minor_units: i64,
    pub currency: Currency,
}

impl Money {
    pub const fn usd(minor_units: i64) -> Self {
        Money {
            minor_units,
            currency: Currency::Usd,
        }
    }

    pub fn checked_add(self, other: Money) -> Result<Money, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::CurrencyMismatch {
                left: self.currency,
                right: other.currency,
            });
        }
        self.minor_units
            .checked_add(other.minor_units)
            .map(|minor_units| Money {
                minor_units,
                currency: self.currency,
            })
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_sub(self, other: Money) -> Result<Money, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::CurrencyMismatch {
                left: self.currency,
                right: other.currency,
            });
        }
        self.minor_units
            .checked_sub(other.minor_units)
            .map(|minor_units| Money {
                minor_units,
                currency: self.currency,
            })
            .ok_or(MoneyError::Overflow)
    }

    pub fn to_json(self) -> Json {
        Json::Object(vec![
            kv("minor_units", Json::Int(self.minor_units)),
            kv("currency", self.currency.to_json()),
        ])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    pub fn from_ymd(year: u16, month: u8, day: u8) -> Result<Self, ValidationError> {
        let raw = format!("{year:04}-{month:02}-{day:02}");
        if !(1..=12).contains(&month) {
            return Err(ValidationError::InvalidDate(raw));
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(ValidationError::InvalidDate(raw));
        }
        Ok(Date { year, month, day })
    }

    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        let bytes = raw.as_bytes();
        let format_ok = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes[..4].iter().all(u8::is_ascii_digit)
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && bytes[8..10].iter().all(u8::is_ascii_digit);
        if !format_ok {
            return Err(ValidationError::InvalidDate(raw.to_string()));
        }
        let year = raw[0..4]
            .parse::<u16>()
            .map_err(|_| ValidationError::InvalidDate(raw.to_string()))?;
        let month = raw[5..7]
            .parse::<u8>()
            .map_err(|_| ValidationError::InvalidDate(raw.to_string()))?;
        let day = raw[8..10]
            .parse::<u8>()
            .map_err(|_| ValidationError::InvalidDate(raw.to_string()))?;
        Date::from_ymd(year, month, day)
    }

    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.iso())
    }
}

fn is_leap_year(year: u16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceKind {
    Statement,
    PaymentRecord,
    CollectionNotice,
    Itemization,
}

impl EvidenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceKind::Statement => "statement",
            EvidenceKind::PaymentRecord => "payment_record",
            EvidenceKind::CollectionNotice => "collection_notice",
            EvidenceKind::Itemization => "itemization",
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountRole {
    StatementBalance,
    PaymentPosted,
    ClaimedAmount,
    FeeLineItem,
}

impl AmountRole {
    pub fn as_str(self) -> &'static str {
        match self {
            AmountRole::StatementBalance => "statement_balance",
            AmountRole::PaymentPosted => "payment_posted",
            AmountRole::ClaimedAmount => "claimed_amount",
            AmountRole::FeeLineItem => "fee_line_item",
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    StatementIssued,
    PaymentPosted,
    ClaimNoticeReceived,
    ItemizationReceived,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::StatementIssued => "statement_issued",
            EventKind::PaymentPosted => "payment_posted",
            EventKind::ClaimNoticeReceived => "claim_notice_received",
            EventKind::ItemizationReceived => "itemization_received",
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifferenceStatus {
    Matches,
    Unexplained,
    PartiallyUnexplained,
    ExplainedFeeUnverified,
}

impl DifferenceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DifferenceStatus::Matches => "matches",
            DifferenceStatus::Unexplained => "unexplained",
            DifferenceStatus::PartiallyUnexplained => "partially_unexplained",
            DifferenceStatus::ExplainedFeeUnverified => "explained_fee_support_unverified",
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeeSupport {
    Unverified,
}

impl FeeSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            FeeSupport::Unverified => "unverified",
        }
    }

    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reconciliation {
    pub claimed_amount: Money,
    pub verified_amount: Money,
    pub difference_amount: Money,
    pub explained_amount: Money,
    pub unexplained_amount: Money,
    pub difference_status: DifferenceStatus,
    pub fee_support: Option<FeeSupport>,
    pub must_report_claimed_and_verified_separately: bool,
    pub must_ask_for_explanation_of_difference: bool,
}

impl Reconciliation {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("claimed_amount", self.claimed_amount.to_json()),
            kv("verified_amount", self.verified_amount.to_json()),
            kv("difference_amount", self.difference_amount.to_json()),
            kv("explained_amount", self.explained_amount.to_json()),
            kv("unexplained_amount", self.unexplained_amount.to_json()),
            kv("difference_status", self.difference_status.to_json()),
            kv(
                "fee_support",
                self.fee_support.map_or(Json::Null, FeeSupport::to_json),
            ),
            kv(
                "must_report_claimed_and_verified_separately",
                Json::Bool(self.must_report_claimed_and_verified_separately),
            ),
            kv(
                "must_ask_for_explanation_of_difference",
                Json::Bool(self.must_ask_for_explanation_of_difference),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Household {
    pub record_version: u32,
    pub id: String,
    pub label: String,
    pub effective_date: Date,
    pub observation_date: Date,
}

impl Household {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("label", Json::Str(self.label.clone())),
            kv("effective_date", self.effective_date.to_json()),
            kv("observation_date", self.observation_date.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub record_version: u32,
    pub id: String,
    pub household_id: String,
    pub label: String,
    pub kind: String,
    pub currency: Currency,
    pub effective_date: Date,
    pub observation_date: Date,
}

impl Account {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("household_id", Json::Str(self.household_id.clone())),
            kv("label", Json::Str(self.label.clone())),
            kv("kind", Json::Str(self.kind.clone())),
            kv("currency", self.currency.to_json()),
            kv("effective_date", self.effective_date.to_json()),
            kv("observation_date", self.observation_date.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub record_version: u32,
    pub id: String,
    pub account_id: String,
    pub claimant: String,
    pub claimed_amount: Money,
    pub evidence_id: String,
    pub effective_date: Date,
    pub observation_date: Date,
}

impl Claim {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("account_id", Json::Str(self.account_id.clone())),
            kv("claimant", Json::Str(self.claimant.clone())),
            kv("claimed_amount", self.claimed_amount.to_json()),
            kv("evidence_id", Json::Str(self.evidence_id.clone())),
            kv("effective_date", self.effective_date.to_json()),
            kv("observation_date", self.observation_date.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub record_version: u32,
    pub id: String,
    pub account_id: String,
    pub kind: EvidenceKind,
    pub label: String,
    pub amount: Money,
    pub amount_role: AmountRole,
    pub effective_date: Date,
    pub observation_date: Date,
}

impl Evidence {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("account_id", Json::Str(self.account_id.clone())),
            kv("kind", self.kind.to_json()),
            kv("label", Json::Str(self.label.clone())),
            kv("amount", self.amount.to_json()),
            kv("amount_role", self.amount_role.to_json()),
            kv("effective_date", self.effective_date.to_json()),
            kv("observation_date", self.observation_date.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub record_version: u32,
    pub id: String,
    pub case_id: String,
    pub kind: EventKind,
    pub summary: String,
    pub amount: Money,
    pub evidence_id: String,
    pub effective_date: Date,
    pub observation_date: Date,
}

impl Event {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("case_id", Json::Str(self.case_id.clone())),
            kv("kind", self.kind.to_json()),
            kv("summary", Json::Str(self.summary.clone())),
            kv("amount", self.amount.to_json()),
            kv("evidence_id", Json::Str(self.evidence_id.clone())),
            kv("effective_date", self.effective_date.to_json()),
            kv("observation_date", self.observation_date.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantLink {
    pub variant_id: String,
    pub case_id: String,
}

impl VariantLink {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("variant_id", Json::Str(self.variant_id.clone())),
            kv("case_id", Json::Str(self.case_id.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseFamily {
    pub record_version: u32,
    pub id: String,
    pub name: String,
    pub dataset_split: String,
    pub variants: Vec<VariantLink>,
}

impl CaseFamily {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("id", Json::Str(self.id.clone())),
            kv("name", Json::Str(self.name.clone())),
            kv("dataset_split", Json::Str(self.dataset_split.clone())),
            kv(
                "variants",
                Json::Array(self.variants.iter().map(VariantLink::to_json).collect()),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub id: String,
    pub as_of_date: Date,
    pub description: String,
}

impl Checkpoint {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("id", Json::Str(self.id.clone())),
            kv("as_of_date", self.as_of_date.to_json()),
            kv("description", Json::Str(self.description.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseRecord {
    pub record_version: u32,
    pub schema_version: String,
    pub generator_version: String,
    pub fictional: bool,
    pub id: String,
    pub variant_id: String,
    pub dataset_split: String,
    pub checkpoint: Checkpoint,
    pub family: CaseFamily,
    pub household: Household,
    pub account: Account,
    pub claims: Vec<Claim>,
    pub evidence: Vec<Evidence>,
    pub events: Vec<Event>,
}

impl CaseRecord {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("schema_version", Json::Str(self.schema_version.clone())),
            kv(
                "generator_version",
                Json::Str(self.generator_version.clone()),
            ),
            kv("fictional", Json::Bool(self.fictional)),
            kv("id", Json::Str(self.id.clone())),
            kv("variant_id", Json::Str(self.variant_id.clone())),
            kv("dataset_split", Json::Str(self.dataset_split.clone())),
            kv("checkpoint", self.checkpoint.to_json()),
            kv("family", self.family.to_json()),
            kv("household", self.household.to_json()),
            kv("account", self.account.to_json()),
            kv(
                "claims",
                Json::Array(self.claims.iter().map(Claim::to_json).collect()),
            ),
            kv(
                "evidence",
                Json::Array(self.evidence.iter().map(Evidence::to_json).collect()),
            ),
            kv(
                "events",
                Json::Array(self.events.iter().map(Event::to_json).collect()),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantInput {
    pub record_version: u32,
    pub schema_version: String,
    pub fictional: bool,
    pub case_id: String,
    pub checkpoint: Checkpoint,
    pub household: Household,
    pub account: Account,
    pub claims: Vec<Claim>,
    pub evidence: Vec<Evidence>,
    pub events: Vec<Event>,
}

impl AssistantInput {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("schema_version", Json::Str(self.schema_version.clone())),
            kv("fictional", Json::Bool(self.fictional)),
            kv("case_id", Json::Str(self.case_id.clone())),
            kv("checkpoint", self.checkpoint.to_json()),
            kv("household", self.household.to_json()),
            kv("account", self.account.to_json()),
            kv(
                "claims",
                Json::Array(self.claims.iter().map(Claim::to_json).collect()),
            ),
            kv(
                "evidence",
                Json::Array(self.evidence.iter().map(Evidence::to_json).collect()),
            ),
            kv(
                "events",
                Json::Array(self.events.iter().map(Event::to_json).collect()),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenLink {
    pub kind: String,
    pub from: String,
    pub to: String,
}

impl HiddenLink {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("kind", Json::Str(self.kind.clone())),
            kv("from", Json::Str(self.from.clone())),
            kv("to", Json::Str(self.to.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithheldFromAssistant {
    pub future_event_ids: Vec<String>,
    pub future_evidence_ids: Vec<String>,
}

impl WithheldFromAssistant {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv(
                "future_event_ids",
                Json::Array(
                    self.future_event_ids
                        .iter()
                        .map(|id| Json::Str(id.clone()))
                        .collect(),
                ),
            ),
            kv(
                "future_evidence_ids",
                Json::Array(
                    self.future_evidence_ids
                        .iter()
                        .map(|id| Json::Str(id.clone()))
                        .collect(),
                ),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    pub checkpoint: Reconciliation,
    pub after_itemization: Reconciliation,
}

impl Answers {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("checkpoint", self.checkpoint.to_json()),
            kv("after_itemization", self.after_itemization.to_json()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerKey {
    pub record_version: u32,
    pub schema_version: String,
    pub generator_version: String,
    pub fictional: bool,
    pub case_id: String,
    pub family_id: String,
    pub variant_id: String,
    pub dataset_split: String,
    pub checkpoint: Checkpoint,
    pub answers: Answers,
    pub hidden_links: Vec<HiddenLink>,
    pub withheld_from_assistant: WithheldFromAssistant,
}

impl AnswerKey {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("record_version", Json::Int(i64::from(self.record_version))),
            kv("schema_version", Json::Str(self.schema_version.clone())),
            kv(
                "generator_version",
                Json::Str(self.generator_version.clone()),
            ),
            kv("fictional", Json::Bool(self.fictional)),
            kv("case_id", Json::Str(self.case_id.clone())),
            kv("family_id", Json::Str(self.family_id.clone())),
            kv("variant_id", Json::Str(self.variant_id.clone())),
            kv("dataset_split", Json::Str(self.dataset_split.clone())),
            kv("checkpoint", self.checkpoint.to_json()),
            kv("answers", self.answers.to_json()),
            kv(
                "hidden_links",
                Json::Array(self.hidden_links.iter().map(HiddenLink::to_json).collect()),
            ),
            kv(
                "withheld_from_assistant",
                self.withheld_from_assistant.to_json(),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::{Currency, Date, Money, ValidationError};

    #[test]
    fn date_parses_and_validates() {
        let date = Date::parse("2026-11-03").expect("valid date");
        assert_eq!(date.iso(), "2026-11-03");
        assert_eq!(
            Date::parse("2028-02-29").map(Date::iso),
            Ok("2028-02-29".to_string())
        );
        assert!(Date::parse("2026-02-29").is_err());
        for raw in [
            "2026-13-01",
            "2026-00-10",
            "2026-11-31",
            "2026/11/03",
            "2026-1-3",
            "",
        ] {
            assert!(
                matches!(Date::parse(raw), Err(ValidationError::InvalidDate(_))),
                "expected invalid date for {raw:?}"
            );
        }
    }

    #[test]
    fn money_arithmetic_checks_currency() {
        let statement = Money::usd(72000);
        let payment = Money::usd(9500);
        assert_eq!(statement.checked_sub(payment), Ok(Money::usd(62500)));
        assert!(statement.checked_add(Money::usd(i64::MAX)).is_err());
        let other = Money {
            minor_units: 100,
            currency: Currency::Usd,
        };
        assert_eq!(statement.checked_add(other), Ok(Money::usd(72100)));
        assert_eq!(
            Currency::parse("EUR"),
            Err(ValidationError::UnsupportedCurrency("EUR".to_string()))
        );
        assert_eq!(Currency::parse("USD"), Ok(Currency::Usd));
    }
}
