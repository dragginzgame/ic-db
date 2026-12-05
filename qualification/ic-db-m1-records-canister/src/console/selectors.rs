//! Each fixture aggregate names its typed operation and display mapping once.
//! Immediate and retained callers supply their own terminal and result envelope.
use super::{message, summary_measure};
use crate::schema::{BinaryObject, DecimalRow, Document, Entry};
use ic_db::{Error, SummaryMeasure};
use ic_db_cli::selector::{
    FixtureSelect::{self, Grouped},
    Operation::*,
};

macro_rules! each_entity_selector {
    (($emit:ident) $({$($declaration:tt)*})+) => { $( $emit! { $($declaration)* } )+ };
}

macro_rules! entity_selectors {
    ($emit:ident) => { entity_selectors!(each_entity_selector; $emit); };
    ($emit:ident; $($args:tt)*) => {
        $emit! { ($($args)*)
        { EntrySelector, entry for Entry(query) {
            Scalar {
                Count => Scalar(Count, None)
                    => query.count() => display_count;
                CountAmount => Scalar(Count, Some("amount"))
                    => query.count_field("amount") => display_count;
                DistinctCountAmount => Scalar(DistinctCount, Some("amount"))
                    => query.count_distinct::<AmountOnly>() => display_count;
                DistinctCountCategory => Scalar(DistinctCount, Some("category"))
                    => query.count_distinct::<CategoryOnly>() => display_count;
                SumAmount => Scalar(Sum, Some("amount"))
                    => query.sum::<TotalAmount>()
                    => |step| display_optional(step, "amount", |r| r.amount.to_string());
                AvgAmount => Scalar(Avg, Some("amount"))
                    => query.avg::<AverageAmount>()
                    => |step| display_optional(step, "amount", |r| r.amount.to_string());
                MinAmount => Scalar(Min, Some("amount"))
                    => query.min::<AmountOnly>()
                    => |step| display_optional(step, "amount", |r| r.amount.to_string());
                MaxAmount => Scalar(Max, Some("amount"))
                    => query.max::<AmountOnly>()
                    => |step| display_optional(step, "amount", |r| r.amount.to_string());
            }
            Distinct {
                DistinctAmount retained_only => Scalar(Distinct, Some("amount"))
                    => query.distinct::<AmountOnly>() => display_amounts;
            }
            Grouped {
                CategoryCount [Nat64] => Grouped("category", Count, None)
                    => query.group_count::<CategoryOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryCountAmount [Nat64] => Grouped("category", Count, Some("amount"))
                    => query.group_count_field::<CategoryOnly>("amount")
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryDistinctCountAmount [Nat64] => Grouped("category", DistinctCount, Some("amount"))
                    => query.group_count_distinct::<CategoryOnly, AmountOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryDistinctCountCategory [Nat64] => Grouped("category", DistinctCount, Some("category"))
                    => query.group_count_distinct::<CategoryOnly, CategoryOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategorySummaryAmount [AmountSummary] => Grouped("category", Summary, Some("amount"))
                    => query.group_summary::<CategoryOnly, TotalAmount, AverageAmount>()
                    => |step| display_summary(step, "category", super::entry_summary_row);
                CategorySumAmount [Nat128] => Grouped("category", Sum, Some("amount"))
                    => query.group_sum::<CategoryOnly, TotalAmount>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryAvgAmount [Decimal] => Grouped("category", Avg, Some("amount"))
                    => query.group_avg::<CategoryOnly, AverageAmount>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryMinAmount [Nat64] => Grouped("category", Min, Some("amount"))
                    => query.group_min::<CategoryOnly, AmountOnly>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryMaxAmount [Nat64] => Grouped("category", Max, Some("amount"))
                    => query.group_max::<CategoryOnly, AmountOnly>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
            }
        }}

        { DecimalRowSelector, decimal for DecimalRow(query) {
            Scalar {
                CountValue => Scalar(Count, Some("value"))
                    => query.count_field("value") => display_count;
                DistinctCountValue => Scalar(DistinctCount, Some("value"))
                    => query.count_distinct::<TotalDecimal>() => display_count;
                CountMaybe => Scalar(Count, Some("maybe"))
                    => query.count_field("maybe") => display_count;
                DistinctCountMaybe => Scalar(DistinctCount, Some("maybe"))
                    => query.count_distinct::<OptionalDecimal>() => display_count;
                Count => Scalar(Count, None)
                    => query.count() => display_count;
                MinValue => Scalar(Min, Some("value"))
                    => query.min::<TotalDecimal>()
                    => |step| display_optional(step, "value", |r| r.value.to_string());
                MaxValue => Scalar(Max, Some("value"))
                    => query.max::<TotalDecimal>()
                    => |step| display_optional(step, "value", |r| r.value.to_string());
                MinMaybe => Scalar(Min, Some("maybe"))
                    => query.min::<OptionalDecimal>()
                    => |step| display_optional(step, "maybe", |r| optional(r.maybe));
                MaxMaybe => Scalar(Max, Some("maybe"))
                    => query.max::<OptionalDecimal>()
                    => |step| display_optional(step, "maybe", |r| optional(r.maybe));
                SumValue => Scalar(Sum, Some("value"))
                    => query.sum::<TotalDecimal>()
                    => |step| display_optional(step, "value", |r| r.value.to_string());
                AvgValue => Scalar(Avg, Some("value"))
                    => query.avg::<TotalDecimal>()
                    => |step| display_optional(step, "value", |r| r.value.to_string());
                SumMaybe => Scalar(Sum, Some("maybe"))
                    => query.sum::<OptionalDecimal>()
                    => |step| display_optional(step, "maybe", |r| optional(r.maybe));
                AvgMaybe => Scalar(Avg, Some("maybe"))
                    => query.avg::<OptionalDecimal>()
                    => |step| display_optional(step, "maybe", |r| optional(r.maybe));
            }
            Grouped {
                ZoneCountValue [Nat64] => Grouped("zone", Count, Some("value"))
                    => query.group_count_field::<ZoneOnly>("value")
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneDistinctCountValue [Nat64] => Grouped("zone", DistinctCount, Some("value"))
                    => query.group_count_distinct::<ZoneOnly, TotalDecimal>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneCountMaybe [Nat64] => Grouped("zone", Count, Some("maybe"))
                    => query.group_count_field::<ZoneOnly>("maybe")
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneDistinctCountMaybe [Nat64] => Grouped("zone", DistinctCount, Some("maybe"))
                    => query.group_count_distinct::<ZoneOnly, OptionalDecimal>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneCount [Nat64] => Grouped("zone", Count, None)
                    => query.group_count::<ZoneOnly>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneMinValue [Decimal] => Grouped("zone", Min, Some("value"))
                    => query.group_min::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneMaxValue [Decimal] => Grouped("zone", Max, Some("value"))
                    => query.group_max::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneMinMaybe [Decimal] => Grouped("zone", Min, Some("maybe"))
                    => query.group_min::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneMaxMaybe [Decimal] => Grouped("zone", Max, Some("maybe"))
                    => query.group_max::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneSummaryValue [DecimalSummary] => Grouped("zone", Summary, Some("value"))
                    => query.group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>()
                    => |step| display_summary(step, "zone", super::decimal_summary_row);
                ZoneSummaryMaybe [DecimalSummary] => Grouped("zone", Summary, Some("maybe"))
                    => query.group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>()
                    => |step| display_summary(step, "zone", super::optional_summary_row);
                ZoneSumValue [Decimal] => Grouped("zone", Sum, Some("value"))
                    => query.group_sum::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneAvgValue [Decimal] => Grouped("zone", Avg, Some("value"))
                    => query.group_avg::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneSumMaybe [Decimal] => Grouped("zone", Sum, Some("maybe"))
                    => query.group_sum::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneAvgMaybe [Decimal] => Grouped("zone", Avg, Some("maybe"))
                    => query.group_avg::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
            }
        }}

        { DocumentSelector, document for Document(query) {
            Scalar {
                Count => Scalar(Count, None)
                    => query.count() => display_count;
                CountNote => Scalar(Count, Some("note"))
                    => query.count_field("note") => display_count;
                CountPriority => Scalar(Count, Some("priority"))
                    => query.count_field("priority") => display_count;
                DistinctCountNote => Scalar(DistinctCount, Some("note"))
                    => query.count_distinct::<NoteOnly>() => display_count;
                MinNote => Scalar(Min, Some("note"))
                    => query.min::<NoteOnly>()
                    => |step| display_optional(step, "note", |r| optional(r.note));
                MaxNote => Scalar(Max, Some("note"))
                    => query.max::<NoteOnly>()
                    => |step| display_optional(step, "note", |r| optional(r.note));
                MinPriority => Scalar(Min, Some("priority"))
                    => query.min::<PriorityOnly>()
                    => |step| display_optional(step, "priority", |r| optional(r.priority));
                MaxPriority => Scalar(Max, Some("priority"))
                    => query.max::<PriorityOnly>()
                    => |step| display_optional(step, "priority", |r| optional(r.priority));
                SumPriority => Scalar(Sum, Some("priority"))
                    => query.sum::<TotalPriority>()
                    => |step| display_optional(step, "priority", |r| optional(r.priority));
                SumScore => Scalar(Sum, Some("score"))
                    => query.sum::<TotalScore>()
                    => |step| display_optional(step, "score", |r| r.score.to_string());
            }
            Grouped {
                EntryIdCount [Nat64] retained_only => Grouped("entry_id", Count, None)
                    => query.group_count::<EntryIdOnly>()
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdCountNote [Nat64] retained_only => Grouped("entry_id", Count, Some("note"))
                    => query.group_count_field::<EntryIdOnly>("note")
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdCountPriority [Nat64] retained_only => Grouped("entry_id", Count, Some("priority"))
                    => query.group_count_field::<EntryIdOnly>("priority")
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdDistinctCountNote [Nat64] => Grouped("entry_id", DistinctCount, Some("note"))
                    => query.group_count_distinct::<EntryIdOnly, NoteOnly>()
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdMinNote [Text] => Grouped("entry_id", Min, Some("note"))
                    => query.group_min::<EntryIdOnly, NoteOnly>()
                    => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
                EntryIdMaxNote [Text] => Grouped("entry_id", Max, Some("note"))
                    => query.group_max::<EntryIdOnly, NoteOnly>()
                    => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
                EntryIdMinPriority [Nat64] => Grouped("entry_id", Min, Some("priority"))
                    => query.group_min::<EntryIdOnly, PriorityOnly>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdMaxPriority [Nat64] => Grouped("entry_id", Max, Some("priority"))
                    => query.group_max::<EntryIdOnly, PriorityOnly>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdSumPriority [Nat128] => Grouped("entry_id", Sum, Some("priority"))
                    => query.group_sum::<EntryIdOnly, TotalPriority>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdSumScore [Int128] => Grouped("entry_id", Sum, Some("score"))
                    => query.group_sum::<EntryIdOnly, TotalScore>()
                    => |step| display_values(step, ["entry_id", "score"], |k| k.entry_id.to_string(), |r| r.score.to_string());
            }
        }}

        { BinaryObjectSelector, blob for BinaryObject(query) {
            Scalar {
                Count => Scalar(Count, None)
                    => query.count() => display_count;
                CountPayload => Scalar(Count, Some("payload"))
                    => query.count_field("payload") => display_count;
                CountOptional => Scalar(Count, Some("optional"))
                    => query.count_field("optional") => display_count;
                DistinctCountPayload => Scalar(DistinctCount, Some("payload"))
                    => query.count_distinct::<Payload>() => display_count;
                DistinctCountOptional => Scalar(DistinctCount, Some("optional"))
                    => query.count_distinct::<Optional>() => display_count;
                MinPayload => Scalar(Min, Some("payload"))
                    => query.min::<Payload>()
                    => |step| display_optional(step, "payload", |r| super::hex(&r.payload));
                MaxPayload => Scalar(Max, Some("payload"))
                    => query.max::<Payload>()
                    => |step| display_optional(step, "payload", |r| super::hex(&r.payload));
                MinOptional => Scalar(Min, Some("optional"))
                    => query.min::<Optional>() => display_blob_extremum;
                MaxOptional => Scalar(Max, Some("optional"))
                    => query.max::<Optional>() => display_blob_extremum;
            }
            Grouped {
                PayloadCount [Nat64] => Grouped("payload", Count, None)
                    => query.group_count::<Payload>()
                    => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
                PayloadCountOptional [Nat64] => Grouped("payload", Count, Some("optional"))
                    => query.group_count_field::<Payload>("optional")
                    => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
                OptionalCount [Nat64] => Grouped("optional", Count, None)
                    => query.group_count::<Optional>()
                    => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
                OptionalCountOptional [Nat64] => Grouped("optional", Count, Some("optional"))
                    => query.group_count_field::<Optional>("optional")
                    => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
            }
        }}
        }
    };
}

pub(super) trait GroupThresholds {
    fn threshold(select: &FixtureSelect) -> Threshold;
}

///
/// Threshold
/// Operand type accepted by a grouped fixture selector.
///
#[derive(Clone, Copy)]
pub(super) enum Threshold {
    Nat64,
    Nat128,
    Int128,
    Text,
    Decimal,
    AmountSummary,
    DecimalSummary,
}

impl Threshold {
    pub(super) fn parse(
        self,
        value: &str,
    ) -> Result<(Option<SummaryMeasure>, ic_db::IndexValue<'_>), String> {
        use ic_db::IndexValue;

        fn number<T: std::str::FromStr>(value: &str) -> Result<T, String> {
            value.parse().map_err(|_| message(Error::InvalidOperand))
        }

        if value.len() > 64 {
            return Err(message(Error::InvalidOperand));
        }
        let operand = match self {
            Self::Nat64 => IndexValue::Nat64(number(value)?),
            Self::Nat128 => IndexValue::Nat128(number(value)?),
            Self::Int128 => IndexValue::Int128(number(value)?),
            Self::Text => value.into(),
            Self::Decimal => IndexValue::Decimal(number(value)?),
            Self::AmountSummary | Self::DecimalSummary => {
                let (name, value) = value
                    .split_once(':')
                    .ok_or("summary bound requires count:VALUE, sum:VALUE or avg:VALUE")?;
                let measure = summary_measure(name)?;
                let operand = match measure {
                    SummaryMeasure::Count => IndexValue::Nat64(number(value)?),
                    SummaryMeasure::Sum if matches!(self, Self::AmountSummary) => {
                        IndexValue::Nat128(number(value)?)
                    }
                    SummaryMeasure::Sum | SummaryMeasure::Average => {
                        IndexValue::Decimal(number(value)?)
                    }
                };
                return Ok((Some(measure), operand));
            }
        };

        Ok((None, operand))
    }
}

macro_rules! group_thresholds {
    ($selector:ident, $immediate:ident for $entity:ident ($query:ident) {
        Scalar $scalars:tt
        $(Distinct $distinct:tt)?
        Grouped { $($variant:ident [$bound:ident] $($mode:ident)? => $text:pat => $operation:expr => $render:expr;)+ }
    }) => {
        impl GroupThresholds for $entity {
            fn threshold(select: &FixtureSelect) -> Threshold {
                match select.as_ref() {
                    $($text => Threshold::$bound,)+
                    // The fixture also accepts counts on dynamic fields. The terminal
                    // owns admission of bounds on row and ungrouped requests.
                    _ => Threshold::Nat64,
                }
            }
        }
    };
}

entity_selectors!(group_thresholds);
