//! Each fixture aggregate names its typed operation and display mapping once.
//! Immediate and retained callers supply their own terminal and result envelope.
macro_rules! entity_selectors {
    ($emit:ident) => {
        $emit! { EntrySelector, entry for Entry(query) {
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
                CategoryCount => Grouped("category", Count, None)
                    => query.group_count::<CategoryOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryCountAmount => Grouped("category", Count, Some("amount"))
                    => query.group_count_field::<CategoryOnly>("amount")
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryDistinctCountAmount => Grouped("category", DistinctCount, Some("amount"))
                    => query.group_count_distinct::<CategoryOnly, AmountOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategoryDistinctCountCategory => Grouped("category", DistinctCount, Some("category"))
                    => query.group_count_distinct::<CategoryOnly, CategoryOnly>()
                    => |step| display_counts(step, "category", |k| k.category.to_string());
                CategorySummaryAmount => Grouped("category", Summary, Some("amount"))
                    => query.group_summary::<CategoryOnly, TotalAmount, AverageAmount>()
                    => |step| display_summary(step, "category", super::entry_summary_row);
                CategorySumAmount => Grouped("category", Sum, Some("amount"))
                    => query.group_sum::<CategoryOnly, TotalAmount>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryAvgAmount => Grouped("category", Avg, Some("amount"))
                    => query.group_avg::<CategoryOnly, AverageAmount>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryMinAmount => Grouped("category", Min, Some("amount"))
                    => query.group_min::<CategoryOnly, AmountOnly>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
                CategoryMaxAmount => Grouped("category", Max, Some("amount"))
                    => query.group_max::<CategoryOnly, AmountOnly>()
                    => |step| display_values(step, ["category", "amount"], |k| k.category.to_string(), |r| r.amount.to_string());
            }
        }}

        $emit! { DecimalRowSelector, decimal for DecimalRow(query) {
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
                ZoneCountValue => Grouped("zone", Count, Some("value"))
                    => query.group_count_field::<ZoneOnly>("value")
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneDistinctCountValue => Grouped("zone", DistinctCount, Some("value"))
                    => query.group_count_distinct::<ZoneOnly, TotalDecimal>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneCountMaybe => Grouped("zone", Count, Some("maybe"))
                    => query.group_count_field::<ZoneOnly>("maybe")
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneDistinctCountMaybe => Grouped("zone", DistinctCount, Some("maybe"))
                    => query.group_count_distinct::<ZoneOnly, OptionalDecimal>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneCount => Grouped("zone", Count, None)
                    => query.group_count::<ZoneOnly>()
                    => |step| display_counts(step, "zone", |k| k.zone.to_string());
                ZoneMinValue => Grouped("zone", Min, Some("value"))
                    => query.group_min::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneMaxValue => Grouped("zone", Max, Some("value"))
                    => query.group_max::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneMinMaybe => Grouped("zone", Min, Some("maybe"))
                    => query.group_min::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneMaxMaybe => Grouped("zone", Max, Some("maybe"))
                    => query.group_max::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneSummaryValue => Grouped("zone", Summary, Some("value"))
                    => query.group_summary::<ZoneOnly, TotalDecimal, TotalDecimal>()
                    => |step| display_summary(step, "zone", super::decimal_summary_row);
                ZoneSummaryMaybe => Grouped("zone", Summary, Some("maybe"))
                    => query.group_summary::<ZoneOnly, OptionalDecimal, OptionalDecimal>()
                    => |step| display_summary(step, "zone", super::optional_summary_row);
                ZoneSumValue => Grouped("zone", Sum, Some("value"))
                    => query.group_sum::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneAvgValue => Grouped("zone", Avg, Some("value"))
                    => query.group_avg::<ZoneOnly, TotalDecimal>()
                    => |step| display_values(step, ["zone", "value"], |k| k.zone.to_string(), |r| r.value.to_string());
                ZoneSumMaybe => Grouped("zone", Sum, Some("maybe"))
                    => query.group_sum::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
                ZoneAvgMaybe => Grouped("zone", Avg, Some("maybe"))
                    => query.group_avg::<ZoneOnly, OptionalDecimal>()
                    => |step| display_values(step, ["zone", "maybe"], |k| k.zone.to_string(), |r| optional(r.maybe));
            }
        }}

        $emit! { DocumentSelector, document for Document(query) {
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
                EntryIdCount retained_only => Grouped("entry_id", Count, None)
                    => query.group_count::<EntryIdOnly>()
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdCountNote retained_only => Grouped("entry_id", Count, Some("note"))
                    => query.group_count_field::<EntryIdOnly>("note")
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdCountPriority retained_only => Grouped("entry_id", Count, Some("priority"))
                    => query.group_count_field::<EntryIdOnly>("priority")
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdDistinctCountNote => Grouped("entry_id", DistinctCount, Some("note"))
                    => query.group_count_distinct::<EntryIdOnly, NoteOnly>()
                    => |step| display_counts(step, "entry_id", |k| k.entry_id.to_string());
                EntryIdMinNote => Grouped("entry_id", Min, Some("note"))
                    => query.group_min::<EntryIdOnly, NoteOnly>()
                    => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
                EntryIdMaxNote => Grouped("entry_id", Max, Some("note"))
                    => query.group_max::<EntryIdOnly, NoteOnly>()
                    => |step| display_values(step, ["entry_id", "note"], |k| k.entry_id.to_string(), |r| optional(r.note));
                EntryIdMinPriority => Grouped("entry_id", Min, Some("priority"))
                    => query.group_min::<EntryIdOnly, PriorityOnly>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdMaxPriority => Grouped("entry_id", Max, Some("priority"))
                    => query.group_max::<EntryIdOnly, PriorityOnly>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdSumPriority => Grouped("entry_id", Sum, Some("priority"))
                    => query.group_sum::<EntryIdOnly, TotalPriority>()
                    => |step| display_values(step, ["entry_id", "priority"], |k| k.entry_id.to_string(), |r| optional(r.priority));
                EntryIdSumScore => Grouped("entry_id", Sum, Some("score"))
                    => query.group_sum::<EntryIdOnly, TotalScore>()
                    => |step| display_values(step, ["entry_id", "score"], |k| k.entry_id.to_string(), |r| r.score.to_string());
            }
        }}

        $emit! { BinaryObjectSelector, blob for BinaryObject(query) {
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
                PayloadCount => Grouped("payload", Count, None)
                    => query.group_count::<Payload>()
                    => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
                PayloadCountOptional => Grouped("payload", Count, Some("optional"))
                    => query.group_count_field::<Payload>("optional")
                    => |step| display_counts(step, "payload", |k| super::hex(&k.payload));
                OptionalCount => Grouped("optional", Count, None)
                    => query.group_count::<Optional>()
                    => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
                OptionalCountOptional => Grouped("optional", Count, Some("optional"))
                    => query.group_count_field::<Optional>("optional")
                    => |step| display_counts(step, "optional", |k| blob::optional_hex(k.optional));
            }
        }}

    };
}
