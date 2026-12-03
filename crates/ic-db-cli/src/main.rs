#![forbid(unsafe_code)]
//! Local product-record console.

mod commands;
mod schema_json;
mod terminal;
#[cfg(test)]
mod tests;

use clap::{CommandFactory, Parser, Subcommand};
use ic_db_cli::fixture_codec::{self, Direction, MAX_BYTES};
use ic_db_cli::host::instance;
use ic_db_cli::{
    ComparisonFilter, EntityFilters, EntityView, FieldRange, FieldView, FilterComparison,
    FixtureGroupOrder, GroupBounds, IndexView, PayloadFilters, QueryOptions, QueryRequest,
    RetainedSelection, RowFilters, Status, TypeMemberView, TypeView, lowercase_hex,
};
use ic_host_text::{bordered_table, escape};
use ic_testkit::pocket_ic;

use std::{
    io::{self, BufRead, IsTerminal, Write},
    time::Instant,
};

// Payload allowance for the local fixture transport, shared by query and aggregate.
const FIXTURE_OUTPUT_BYTES: u32 = 4096;

#[derive(Clone, Copy)]
enum CallKind {
    Query,
    Update,
}

fn charged_cycles(before: u128, after: u128) -> String {
    match before.checked_sub(after) {
        Some(cycles) if cycles >= 1_000_000 => {
            // Round to one decimal without converting the exact balance to f64.
            let tenths = cycles / 100_000 + u128::from(cycles % 100_000 >= 50_000);

            format!(
                "{}.{:01}M cycles charged ({cycles})",
                tenths / 10,
                tenths % 10
            )
        }
        Some(cycles) => format!("{cycles} cycles charged"),
        None => format!(
            "cycle charge unavailable (balance increased by {})",
            after - before
        ),
    }
}

struct FixtureCalls<'a> {
    pic: &'a pocket_ic::nonblocking::PocketIc,
    canister: pocket_ic::CanisterId,
    statistics: Option<&'a mut Vec<String>>,
}

impl FixtureCalls<'_> {
    async fn invoke(
        &mut self,
        kind: CallKind,
        method: &str,
        payload: Vec<u8>,
    ) -> Result<Vec<u8>, pocket_ic::RejectResponse> {
        let measurement = if let Some(lines) = self.statistics.as_deref_mut() {
            Some((
                lines,
                self.pic.cycle_balance(self.canister).await,
                Instant::now(),
            ))
        } else {
            None
        };
        let result = match kind {
            CallKind::Query => {
                self.pic
                    .query_call(self.canister, self.canister, method, payload)
                    .await
            }
            CallKind::Update => {
                self.pic
                    .update_call(self.canister, self.canister, method, payload)
                    .await
            }
        };
        let Some((lines, before, started)) = measurement else {
            return result;
        };
        let elapsed = started.elapsed();
        let after = self.pic.cycle_balance(self.canister).await;
        let kind = match kind {
            CallKind::Query => "query",
            CallKind::Update => "update",
        };
        let statistics = format!(
            "{kind} call ({method}): {:.2} sec, {}",
            elapsed.as_secs_f64(),
            charged_cycles(before, after)
        );

        lines.push(statistics);
        result
    }

    async fn framed<T: serde::de::DeserializeOwned>(
        &mut self,
        kind: CallKind,
        method: &str,
        id: u64,
        request: &(impl serde::Serialize + ?Sized),
    ) -> Result<T, String> {
        let payload = fixture_codec::encode(request, id, Direction::Request, MAX_BYTES)
            .map_err(|e| e.to_string())?;
        let reply = self
            .invoke(kind, method, payload)
            .await
            .map_err(|e| format!("{e:?}"))?;
        fixture_codec::decode(&reply, id, Direction::Response, MAX_BYTES).map_err(|e| e.to_string())
    }
    async fn fallible<T: serde::de::DeserializeOwned>(
        &mut self,
        kind: CallKind,
        method: &str,
        id: u64,
        request: &(impl serde::Serialize + ?Sized),
    ) -> Result<T, String> {
        self.framed::<Result<T, String>>(kind, method, id, request)
            .await?
    }
}

#[derive(Parser)]
#[command(
    name = "db",
    about = "Inspect schemas and query a local IC DB fixture",
    styles = help_styles(),
    color = help_color()
)]
struct CliArgs {
    #[command(subcommand)]
    command: Option<InputCommand>,
}

fn help_styles() -> clap::builder::Styles {
    use clap::builder::styling::AnsiColor;

    clap::builder::Styles::styled()
        .header(AnsiColor::Cyan.on_default().bold())
        .usage(AnsiColor::Cyan.on_default().bold())
        .literal(AnsiColor::Green.on_default())
        .placeholder(AnsiColor::Yellow.on_default())
}

fn help_color() -> clap::ColorChoice {
    // The foreground terminal is relayed through pipes by the simulator launcher.
    if std::env::var_os("IC_DB_TERMINAL_INPUT").as_deref() == Some(std::ffi::OsStr::new("1"))
        && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
        && std::env::var_os("TERM").as_deref() != Some(std::ffi::OsStr::new("dumb"))
    {
        clap::ColorChoice::Always
    } else {
        clap::ColorChoice::Auto
    }
}

fn parse_console_line(line: &str) -> Result<Option<Action>, clap::Error> {
    // Only split argument words: no shell execution, expansion or SQL parsing.
    let words = shlex::split(line.trim_end_matches(['\r', '\n'])).ok_or_else(|| {
        CliArgs::command().error(
            clap::error::ErrorKind::InvalidValue,
            "unterminated quote or trailing escape",
        )
    })?;

    CliArgs::try_parse_from(std::iter::once("db".to_owned()).chain(words))?.admit()
}

#[derive(Subcommand)]
#[command(mut_subcommands = |command| command.display_order(0))]
enum Command {
    /// Open a downstream package's compiled store schemas in the browser.
    #[command(
        after_help = "Runs the schema owner's examples/db-explorer.rs using Cargo from the current checkout. The example passes its compiled canister rosters to ic_db_explorer::show. Use --json for a metadata-only export."
    )]
    Explorer {
        /// Cargo package containing the db-explorer example (defaults to the current package).
        #[arg(short, long)]
        package: Option<String>,
        /// Print the local URL without launching a browser.
        #[arg(long, conflicts_with = "json")]
        no_open: bool,
        /// Print the compiled catalog as JSON and exit.
        #[arg(long)]
        json: bool,
    },
    /// List entity names and column counts in the current local database.
    Entities {
        /// Emit a JSON array with name and columns for each entity.
        #[arg(long)]
        json: bool,
    },
    /// Inspect generated fields, types, indexes and admitted schema identity.
    #[command(
        after_help = "Optional fields can be absent. Text limits count UTF-8 bytes; Blob limits count raw bytes.\nPresent references require an existing target and restrict its deletion; absent references have no target.\nUse db status for stored schema admission and storage details."
    )]
    Schema {
        /// Exact declared entity name; omit to inspect the whole schema.
        entity: Option<String>,
        /// Emit JSON display data. A single invocation writes only JSON to stdout.
        /// This describes the local fixture; it is not a schema import format.
        #[arg(long)]
        json: bool,
    },
    /// Inspect the manifest identity, entity revision and physical allocation.
    Status,
    /// Read the exact maintained whole-entity row count without scanning rows.
    #[command(
        after_help = "Uses atomic entity metadata; it does not validate every row or index.\nFor filtered counts, use db query ENTITY --select count.\nSupports every entity listed by db entities."
    )]
    Count {
        /// Exact declared entity name; use db entities to list names.
        entity: String,
    },
    /// Run a fixed migration with a real local canister upgrade during copying.
    #[command(
        after_help = "Creates a separate six-row Item fixture, widens amount from Nat64 to Nat128 and adds an indexed label.\nCopies two rows per call, upgrades the local canister, resumes, validates, publishes and cleans the retired source.\nRuns once per console session. All data is temporary; this does not connect to or migrate a deployed database."
    )]
    MigrationDemo,
    /// Leave the console.
    Quit,
}
#[derive(Subcommand)]
#[command(mut_subcommands = |command| command.display_order(0))]
enum InputCommand {
    #[command(flatten)]
    Local(Command),
    /// Run a retained aggregate, displaying progress and each completed result page.
    #[command(
        after_help = "Runs bounded update calls against this temporary fixture, then cancels the job. No partial aggregate is presented as a result.\n--min and --category filter Entry rows; --entry-id filters Document rows. --group-min, --group-max, --group-order and --limit select completed groups. --limit never truncates input.\n--work bounds input candidates per call; --page-size bounds completed groups per response. The fixture and jobs are discarded on exit."
    )]
    Aggregate(AggregateArgs),
    /// Read one fluent page from a local fixture entity.
    #[command(
        after_help = "Order defaults to the primary key. --order-by prefers an ordered index. A complete in-memory sort can return a page when all matches fit. --desc reverses every component.\nIf more sorted matches exist than fit in --limit, the query returns an error. Use --top N for the best 1–32 matches or an indexed order to page through all results. Sorted DISTINCT requires an identity result or all varying projected fields first in --order-by (ignore fields fixed by a mandatory literal equality); the sorter applies --top after deduplication. Duplicates consume scan work.\nUse the returned cursor with --after and the same entity, filters, order, projection and DISTINCT setting. An empty page may still continue.\n--limit counts returned rows; --work counts examined candidates, including duplicates.\n--select id works for all four query entities; id,amount and category work for Entry. Filters use the fields' exact declared types.\nCategory DISTINCT uses live pages with --order-by category even when individual rows in a category fail the filters. Without an explicit sort or an eligible live path, it collects one complete result in first-match order: at most 32 values, no --after, and no partial output when work, state, row or output bounds cannot fit.\n--select exists stops at the first validated match; false requires a proven end of input. --select count counts matching rows; category,count groups Entry rows. Aggregates must finish within --work, refuse --after, --distinct and input ordering, and never return partial aggregates. --limit selects completed groups, not input rows. Extrema return no rows when no present value exists."
    )]
    Query(QueryArgs),
}

enum Action {
    Local(Command),
    Query(QueryRequest),
    Aggregate {
        selection: RetainedSelection,
        work: u32,
        page_size: u32,
    },
}

impl CliArgs {
    fn admit(self) -> Result<Option<Action>, clap::Error> {
        self.command
            .map(InputCommand::into_action)
            .transpose()
            .map_err(|message| {
                Self::command().error(clap::error::ErrorKind::ValueValidation, message)
            })
    }
}

impl InputCommand {
    fn into_action(self) -> Result<Action, String> {
        Ok(match self {
            Self::Local(command) => Action::Local(command),
            Self::Query(args) if args.top.is_some() && !args.select.is_rows() => {
                return Err("top requires a row projection".into());
            }
            Self::Aggregate(args) if args.select.is_rows() => {
                return Err("aggregate requires an aggregate selector".into());
            }
            Self::Query(args) => Action::Query(QueryRequest {
                entity: args.entity,
                cursor: args.after.map(|cursor| cursor.0),
                limit: args.top.unwrap_or(args.limit),
                entity_filters: args.entity_filters,
                order: args.order.order_by,
                descending: args.order.desc,
                work: args.work,
                bytes: FIXTURE_OUTPUT_BYTES,
                select: args.select,
                options: QueryOptions {
                    rows: match (args.top, args.distinct) {
                        (None, false) => ic_db_cli::RowMode::Page,
                        (None, true) => ic_db_cli::RowMode::DistinctPage,
                        (Some(_), false) => ic_db_cli::RowMode::Top,
                        (Some(_), true) => ic_db_cli::RowMode::DistinctTop,
                    },
                    group_bounds: args.group_bounds,
                    group_order: args.group_order,
                    filters: args.filters.into_filters()?,
                },
            }),
            Self::Aggregate(args) => Action::Aggregate {
                work: args.work,
                page_size: args.page_size,
                selection: RetainedSelection {
                    entity: args.entity,
                    select: args.select,
                    entity_filters: args.entity_filters,
                    limit: args.limit,
                    group_bounds: args.group_bounds,
                    group_order: args.group_order,
                    filters: args.filters.into_filters()?,
                    order: (args.order.order_by, args.order.desc),
                },
            },
        })
    }
}

const QUERY_ENTITIES: [&str; 4] = ["Entry", "Document", "DecimalRow", "BinaryObject"];

#[derive(clap::Args, Debug)]
struct AggregateArgs {
    #[arg(value_parser=QUERY_ENTITIES)]
    entity: String,
    /// Entry: distinct:amount pages distinct values with --page-size; --group-order first accepts --order-by and --desc;
    /// count/count:amount, distinct-count:amount or distinct-count:category, and min/max/sum/avg:amount;
    /// Entry supports category,summary:amount; DecimalRow supports zone,summary:value and zone,summary:maybe.
    /// For single measures, prefix with category, for Entry groups. Document: count/count:note/count:priority,
    /// distinct-count:note, min/max:note, min/max:priority, sum:priority/sum:score;
    /// prefix with entry_id, for groups. DecimalRow: count, count/distinct-count/min/max/sum/avg
    /// of :value or :maybe; prefix with zone, for groups. Unknown entity/selector pairs refuse.
    /// BinaryObject: count/count:payload/count:optional, distinct-count:payload or :optional,
    /// min/max:payload or :optional; payload/optional,count or ,count:optional.
    /// Blob payload bounds filter input before accumulation.
    /// DISTINCT counts include absence; count:optional counts only present values.
    #[arg(long, default_value = "count")]
    select: ic_db_cli::selector::FixtureSelect,
    #[command(flatten)]
    filters: FilterArgs,
    #[command(flatten)]
    entity_filters: EntityFilters,
    /// Maximum completed groups across all pages, not an input-row limit.
    #[arg(long, default_value_t=32, value_parser=clap::value_parser!(u32).range(1..=32))]
    limit: u32,
    #[command(flatten)]
    group_bounds: GroupBounds,
    /// For grouped summaries use count:asc, sum:desc, avg:desc or the opposite direction.
    /// Key/key-desc order group keys; asc/desc order aggregate values with ascending key ties.
    #[arg(long, value_enum)]
    group_order: Option<FixtureGroupOrder>,
    #[command(flatten)]
    order: OrderArgs,
    #[arg(long, default_value_t=2, value_parser=clap::value_parser!(u32).range(1..=512))]
    work: u32,
    #[arg(long, default_value_t=2, value_parser=clap::value_parser!(u32).range(1..=32))]
    page_size: u32,
}

#[derive(clap::Args, Debug)]
struct QueryArgs {
    #[arg(default_value="Entry", value_parser=QUERY_ENTITIES)]
    entity: String,
    #[command(flatten)]
    filters: FilterArgs,
    /// Opaque hexadecimal continuation from a previous page (not a row ID).
    #[arg(long, value_name="CURSOR", value_parser=parse_cursor)]
    after: Option<CursorArg>,
    #[arg(long, default_value_t=3, value_parser=clap::value_parser!(u32).range(1..=32))]
    limit: u32,
    /// Return the best N rows as one result, including an unindexed sort.
    #[arg(long, conflicts_with_all = ["after", "limit"], value_parser=clap::value_parser!(u32).range(1..=32))]
    top: Option<u32>,
    #[command(flatten)]
    entity_filters: EntityFilters,
    #[command(flatten)]
    order: OrderArgs,
    #[arg(long, default_value_t=128, value_parser=clap::value_parser!(u32).range(1..=512))]
    work: u32,
    /// full, id, id,amount, category, count, count:FIELD,
    /// category,count or category,count:FIELD. Field counts exclude absence.
    /// Entry supports distinct-count:amount or distinct-count:category, optionally grouped by category.
    /// Document supports distinct-count:note, optionally grouped by entry_id. Distinct tuples include absence.
    /// title or note projects a single Document text field.
    /// exists for any entity: one boolean, stopping at the first match.
    /// min:amount/max:amount for Entry; min:note/max:note and
    /// min:priority/max:priority for Document. Extrema ignore absence.
    /// sum:amount for Entry; sum:priority/sum:score for Document (128-bit results).
    /// category,summary:amount and zone,summary:value or zone,summary:maybe return count, sum and average.
    /// value/maybe project DecimalRow fields, optionally with --distinct.
    /// DecimalRow supports count/distinct-count/min/max/sum:value or :maybe,
    /// optionally grouped by zone. DISTINCT includes one absent value.
    /// avg:amount/category,avg:amount for Entry; avg:value/avg:maybe with optional
    /// zone, grouping for DecimalRow. Averages use Decimal scale 2, ties to even.
    /// Prefix sums/extrema with category, for Entry or entry_id, for Document
    /// to group results; all-absent groups display an absent value.
    /// BinaryObject: payload/optional projections, min/max:payload or :optional,
    /// distinct-count:payload or :optional; payload/optional,count or ,count:optional.
    /// Blob output uses lowercase 0x-prefixed hex; absence displays as —.
    /// DISTINCT counts include absence; count:optional counts only present values.
    #[arg(long, default_value = "full")]
    select: ic_db_cli::selector::FixtureSelect,
    /// Deduplicate projections using live indexed pages or a bounded complete result.
    #[arg(long)]
    distinct: bool,
    #[command(flatten)]
    group_bounds: GroupBounds,
    /// For grouped summaries use count:asc, sum:desc, avg:desc or the opposite direction.
    /// Key/key-desc order group keys; asc/desc order aggregate values with ascending key ties.
    #[arg(long, value_parser = query_group_orders())]
    group_order: Option<FixtureGroupOrder>,
}

fn query_group_orders() -> impl clap::builder::TypedValueParser<Value = FixtureGroupOrder> {
    use clap::{
        ValueEnum,
        builder::{PossibleValuesParser, TypedValueParser},
    };
    let values = FixtureGroupOrder::value_variants()
        .iter()
        .filter(|order| **order != FixtureGroupOrder::First)
        .filter_map(ValueEnum::to_possible_value);
    PossibleValuesParser::new(values).try_map(|name| FixtureGroupOrder::from_str(&name, false))
}

#[derive(clap::Args, Debug)]
struct OrderArgs {
    /// Comma-separated fields with optional :asc or :desc; primary key breaks ties.
    /// Unspecified directions and the implicit primary key ascend; --desc reverses all.
    #[arg(long, value_delimiter = ',', value_name = "FIELDS")]
    order_by: Vec<String>,
    #[arg(long)]
    desc: bool,
}

#[derive(clap::Args, Debug)]
struct FilterArgs {
    /// Match rows with a value in this optional field, including an empty value.
    #[arg(long, value_name = "FIELD")]
    present: Option<String>,
    /// Match rows whose optional field has no value.
    #[arg(long, value_name = "FIELD")]
    absent: Option<String>,
    /// Compare two fields using eq, ne, lt, le, gt or ge. Text and Blob also accept starts-with, ends-with and contains.
    #[arg(long, num_args=3, value_names=["LEFT", "OP", "RIGHT"], action=clap::ArgAction::Set)]
    compare: Vec<String>,
    /// Match a field at or between two other fields on the same row.
    #[arg(long, num_args=3, value_names=["FIELD", "LOWER_FIELD", "UPPER_FIELD"], action=clap::ArgAction::Set)]
    between_fields: Vec<String>,
    /// Match a field below the lower field or above the upper field on the same row.
    #[arg(long, num_args=3, value_names=["FIELD", "LOWER_FIELD", "UPPER_FIELD"], action=clap::ArgAction::Set)]
    not_between_fields: Vec<String>,
    /// Compare a field with literal text using eq, ne, lt, le, gt, ge, starts-with, ends-with or contains.
    #[arg(long, num_args=3, value_names=["FIELD", "OP", "VALUE"], action=clap::ArgAction::Set, allow_hyphen_values=true)]
    text: Vec<String>,
    /// Match a Boolean field against true or false.
    #[arg(long = "bool", num_args=2, value_names=["FIELD", "VALUE"], action=clap::ArgAction::Set)]
    boolean: Vec<String>,
    /// Compare UTF-8 bytes, Blob bytes or collection items using eq, ne, lt, le, gt or ge.
    #[arg(long, num_args=3, value_names=["FIELD", "OP", "N"], action=clap::ArgAction::Set)]
    length: Vec<String>,
    /// BinaryObject.payload >= HEX; use 0x00ff80, or 0x for empty bytes.
    /// Exactly two hex digits per byte, at most 1024 bytes; no text conversion.
    #[arg(long, value_name="HEX", value_parser=parse_blob)]
    payload_min: Option<BlobArg>,
    /// BinaryObject.payload <= HEX; same byte syntax as --payload-min.
    #[arg(long, value_name="HEX", value_parser=parse_blob)]
    payload_max: Option<BlobArg>,
    /// BinaryObject.payload starts with exact raw bytes; combines with range bounds.
    #[arg(long, value_name="HEX", value_parser=parse_blob)]
    payload_prefix: Option<BlobArg>,
    /// BinaryObject.payload ends with HEX; residual filtering consumes scan work.
    #[arg(long, value_name="HEX", value_parser=parse_blob)]
    payload_suffix: Option<BlobArg>,
    /// BinaryObject.payload contains HEX anywhere; 0x matches every present payload.
    #[arg(long, value_name="HEX", value_parser=parse_blob)]
    payload_contains: Option<BlobArg>,
}
impl FilterArgs {
    fn into_filters(self) -> Result<RowFilters, String> {
        fn operands<const N: usize>(args: Vec<String>) -> Result<Option<[String; N]>, String> {
            if args.is_empty() {
                return Ok(None);
            }

            args.try_into()
                .map(Some)
                .map_err(|_| format!("expected {N} filter arguments"))
        }
        fn comparison<T>(
            args: Vec<String>,
            parse: impl FnOnce(String) -> Result<T, String>,
        ) -> Result<Option<ComparisonFilter<T>>, String> {
            operands(args)?
                .map(|[field, op, value]| {
                    let op = <FilterComparison as clap::ValueEnum>::from_str(&op, false)
                        .map_err(|_| format!("unknown comparison '{op}'"))?;
                    Ok(ComparisonFilter {
                        field,
                        op,
                        operand: parse(value)?,
                    })
                })
                .transpose()
        }

        fn range(args: Vec<String>) -> Result<Option<FieldRange>, String> {
            Ok(operands(args)?.map(|[field, lower, upper]| FieldRange {
                field,
                lower,
                upper,
            }))
        }
        let length = comparison(self.length, |n| {
            n.parse::<u32>()
                .map_err(|_| "--length requires an unsigned 32-bit length".into())
        })?;
        let boolean = match operands(self.boolean)? {
            None => None,
            Some([field, value]) => Some((
                field,
                value
                    .parse::<bool>()
                    .map_err(|_| "--bool requires true or false")?,
            )),
        };

        Ok(RowFilters {
            payload: PayloadFilters {
                minimum: self.payload_min.map(|arg| arg.0),
                maximum: self.payload_max.map(|arg| arg.0),
                prefix: self.payload_prefix.map(|arg| arg.0),
                suffix: self.payload_suffix.map(|arg| arg.0),
                contains: self.payload_contains.map(|arg| arg.0),
            },
            compare: comparison(self.compare, Ok)?,
            between_fields: range(self.between_fields)?,
            not_between_fields: range(self.not_between_fields)?,
            text: comparison(self.text, Ok)?,
            boolean,
            length,
            present: self.present,
            absent: self.absent,
        })
    }
}
#[derive(Clone, Debug)]
struct BlobArg(Vec<u8>);
fn parse_blob(text: &str) -> Result<BlobArg, String> {
    let digits = text
        .strip_prefix("0x")
        .ok_or("Blob literals require a 0x prefix")?;
    hex_bytes(digits, 1024)
        .map(BlobArg)
        .ok_or_else(|| "expected 0x followed by 0–1024 complete hexadecimal byte pairs".into())
}

#[derive(Clone, Debug)]
struct CursorArg(Vec<u8>);
fn parse_cursor(text: &str) -> Result<CursorArg, String> {
    let bytes = hex_bytes(text, ic_db::QueryCursor::MAX_ENCODED_BYTES)
        .ok_or("expected a hexadecimal query cursor")?;
    ic_db::QueryCursor::from_bytes(&bytes).map_err(|error| error.to_string())?;
    Ok(CursorArg(bytes))
}

fn hex_bytes(digits: &str, max_bytes: usize) -> Option<Vec<u8>> {
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let (pairs, trailing) = digits.as_bytes().as_chunks::<2>();
    if !trailing.is_empty() || pairs.len() > max_bytes {
        return None;
    }
    pairs
        .iter()
        .map(|&[hi, lo]| Some(nibble(hi)? << 4 | nibble(lo)?))
        .collect()
}

fn print_schema_json(
    fingerprint: [u8; 32],
    entities: &[EntityView],
    types: &[TypeView],
) -> Result<(), String> {
    let document = schema_json::Document::new(&fingerprint, entities, types);
    let mut output = io::stdout().lock();
    serde_json::to_writer_pretty(&mut output, &document).map_err(|e| e.to_string())?;

    writeln!(output).map_err(|e| e.to_string())
}

fn print_schema(entities: Vec<EntityView>, types: Vec<TypeView>) {
    println!(
        "\nSchema: {} {}\n",
        entities.len(),
        if entities.len() == 1 {
            "entity"
        } else {
            "entities"
        }
    );
    for EntityView {
        name,
        primary,
        mut fields,
        indexes,
    } in entities
    {
        println!("{}", escape(&name));
        println!("Primary key: {}\n", escape(&primary.join(", ")));
        fields.sort_by_key(|field| {
            primary
                .iter()
                .position(|name| name == &field.name)
                .unwrap_or(usize::MAX)
        }); // primary first, otherwise canonical order
        let references = fields.iter().any(|field| field.reference.is_some());
        let rows: Vec<Vec<String>> = fields
            .into_iter()
            .map(
                |FieldView {
                     name,
                     kind,
                     optional,
                     info,
                     reference,
                 }| {
                    let key = if primary.contains(&name) {
                        "Primary"
                    } else {
                        "-"
                    };
                    let mut row = vec![
                        name,
                        kind,
                        if optional { "Yes" } else { "No" }.into(),
                        key.into(),
                        if info.is_empty() { "-".into() } else { info },
                    ];
                    if references {
                        row.extend(match reference {
                            Some(ic_db_cli::ReferenceView {
                                target_entity,
                                target_field,
                                weak_store,
                                index,
                                member,
                            }) => {
                                let target = format!("{target_entity}.{target_field}");
                                let relation = member
                                    .map_or_else(|| target.clone(), |m| format!("{m} → {target}"));
                                let lookup = match weak_store {
                                    Some(store) => format!("weak · {store}"),
                                    None => format!(
                                        "({})",
                                        index.unwrap_or_default().replace(',', ", ")
                                    ),
                                };
                                [relation, lookup]
                            }
                            None => ["-".into(), "-".into()],
                        });
                    }

                    row
                },
            )
            .collect();
        let mut columns = vec!["Field", "Type", "Optional", "Key", "Info"];
        if references {
            columns.extend(["References", "Reference index"]);
        }
        println!("{}", bordered_table(&columns, &rows));

        if indexes.is_empty() {
            println!("Indexes: none\n");
        } else {
            let rows: Vec<Vec<String>> = indexes
                .into_iter()
                .map(
                    |IndexView {
                         reference,
                         name,
                         fields,
                         unique,
                         present_only,
                         filter,
                     }| {
                        vec![
                            name,
                            match reference {
                                Some(target) => format!("{} → {target}", fields.join(", ")),
                                None => fields.join(", "),
                            },
                            if unique { "Yes" } else { "No" }.into(),
                            match filter {
                                Some((field, value)) => format!("{field} = {value}"),
                                None if present_only => "All optional keys present".into(),
                                None => "All rows".into(),
                            },
                        ]
                    },
                )
                .collect();
            println!(
                "\nIndexes\n{}\n",
                bordered_table(
                    &["Name", "Fields (in order)", "Unique", "Membership"],
                    &rows
                )
            );
        }
    }
    for TypeView {
        name,
        kind,
        members,
    } in types
    {
        println!("{}: {}", escape(&kind), escape(&name));
        let rows: Vec<Vec<String>> = members
            .into_iter()
            .map(
                |TypeMemberView {
                     name,
                     kind: ty,
                     optional,
                     info,
                 }| {
                    vec![
                        name,
                        ty,
                        if optional { "Yes" } else { "No" }.into(),
                        if info.is_empty() { "-".into() } else { info },
                    ]
                },
            )
            .collect();
        println!(
            "{}\n",
            bordered_table(
                &[
                    match kind.as_str() {
                        "Enum" => "Variant",
                        "Set" => "Item",
                        "Map" => "Role",
                        _ => "Field",
                    },
                    if kind == "Enum" { "Payload" } else { "Type" },
                    "Optional",
                    "Info"
                ],
                &rows
            )
        );
    }
}

fn print_status(
    Status {
        schema,
        incarnation,
        revision,
        pages,
    }: Status,
) {
    let rows = vec![
        vec!["Format".into(), ic_db::MANIFEST_FORMAT.into()],
        vec!["Schema admission".into(), "Exact match".into()],
        vec!["Schema fingerprint".into(), lowercase_hex(&schema, "")],
        vec![
            "Database incarnation".into(),
            lowercase_hex(&incarnation, ""),
        ],
        vec!["Entry revision".into(), revision.to_string()],
        vec![
            "Wasm linear memory".into(),
            format!("{pages} pages (64 KiB each)"),
        ],
    ];
    println!("\n{}", bordered_table(&["Property", "Value"], &rows));
}

fn main() -> Result<(), String> {
    let command = CliArgs::parse().admit().unwrap_or_else(|e| e.exit());
    if let Some(Action::Local(Command::Explorer {
        package,
        no_open,
        json,
    })) = command
    {
        let mut cargo = std::process::Command::new("cargo");
        cargo.args(["run", "--quiet", "--example", "db-explorer"]);
        if let Some(package) = package {
            cargo.args(["--package", &package]);
        }
        cargo.arg("--");
        if no_open {
            cargo.arg("--no-open");
        }
        if json {
            cargo.arg("--json");
        }
        let status = cargo
            .status()
            .map_err(|e| format!("cannot launch the schema example with Cargo: {e}"))?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("db-explorer example exited with {status}"))
        };
    }
    if matches!(command, Some(Action::Local(Command::Quit))) {
        return Ok(());
    }
    if std::env::var_os("IC_TESTKIT_POCKET_IC_URL").is_none() {
        return launch_fixture(io::stdin().is_terminal() && command.is_none());
    }

    tokio::runtime::Runtime::new()
        .map_err(|e| e.to_string())?
        .block_on(run(command))
}

fn launch_fixture(interactive: bool) -> Result<(), String> {
    // The prepared launcher owns the server. Re-enter this binary with its
    // explicit endpoint; the async driver never discovers/spawns a server.
    let runner =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/with-pocketic.sh");
    if !runner.is_file() {
        return Err("set IC_TESTKIT_POCKET_IC_URL to a prepared PocketIC server or install from the matching checkout with make db".into());
    }
    let mut launcher = std::process::Command::new("bash");
    launcher
        .arg(runner)
        .arg(std::env::current_exe().map_err(|e| e.to_string())?)
        .args(std::env::args_os().skip(1));
    let mut editor = interactive
        .then(rustyline::DefaultEditor::new)
        .transpose()
        .map_err(|e| e.to_string())?;
    if interactive {
        // Testkit owns a separate child process group. Only this foreground
        // process may read the terminal; the console receives a pipe instead.
        launcher
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .env("IC_DB_TERMINAL_INPUT", "1");
    }
    let mut child = launcher
        .spawn()
        .map_err(|e| format!("cannot run prepared simulator launcher: {e}"))?;
    let input_result = editor
        .as_mut()
        .map_or(Ok(()), |editor| terminal::relay(&mut child, editor));
    let status = child
        .wait()
        .map_err(|e| format!("cannot wait for simulator launcher: {e}"))?;
    input_result?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("db session failed: {status}"))
    }
}

async fn run(command: Option<Action>) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let prefix = executable
        .parent()
        .and_then(|bin| bin.parent())
        .ok_or("cannot locate installation prefix; reinstall with make db")?;
    let fixture = prefix.join("share/ic-db/m1/records.wasm");
    let wasm = std::fs::read(&fixture)
        .map_err(|e| format!("{}: {e}; reinstall with make db", fixture.display()))?;
    let owned = instance().await?;
    let outcome = session(command, &owned, wasm).await;
    owned.drop().await;

    outcome
}

async fn session(
    command: Option<Action>,
    pic: &pocket_ic::nonblocking::PocketIc,
    wasm: Vec<u8>,
) -> Result<(), String> {
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 2_000_000_000_000).await;
    pic.install_canister(canister, wasm.clone(), vec![], None)
        .await;
    // Private CLI sample data; ordinary Wasm probes supply their own decimal rows.
    let decimal_rows = vec![
        (1_u64, None::<String>, "1.25".to_owned()),
        (2, None, "2.50".to_owned()),
        (3, None, "-0.75".to_owned()),
    ];
    FixtureCalls {
        pic,
        canister,
        statistics: None,
    }
    .framed::<Result<(), u8>>(
        CallKind::Update,
        "decimal_batch",
        67,
        &(decimal_rows, false),
    )
    .await?
    .map_err(|e| format!("decimal fixture setup failed: {e}"))?;
    if !command.as_ref().is_some_and(Action::emits_json) {
        println!("IC DB — LOCAL M1 FIXTURE (fresh temporary database; discarded on exit)");
    }
    let interactive = command.is_none()
        && (io::stdin().is_terminal()
            || std::env::var_os("IC_DB_TERMINAL_INPUT").as_deref()
                == Some(std::ffi::OsStr::new("1")));
    let execute = async |command: Action| -> Result<(), String> {
        let json = command.emits_json();
        let mut statistics = Vec::new();
        let mut calls = FixtureCalls {
            pic,
            canister,
            statistics: Some(&mut statistics),
        };
        let outcome = commands::execute(&mut calls, command, &wasm).await;
        for line in statistics {
            if json || outcome.is_err() {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
        }

        outcome
    };

    if let Some(command) = command {
        execute(command).await
    } else {
        let mut editor = io::stdin()
            .is_terminal()
            .then(rustyline::DefaultEditor::new)
            .transpose()
            .map_err(|e| e.to_string())?;
        let mut input = io::stdin().lock();

        loop {
            let line = if let Some(editor) = editor.as_mut() {
                let Some(line) = terminal::readline(editor)? else {
                    break Ok(());
                };

                line
            } else {
                if interactive {
                    terminal::request_input().map_err(|e| e.to_string())?;
                }
                let mut line = String::new();
                if std::io::Read::take(&mut input, 4097)
                    .read_line(&mut line)
                    .map_err(|e| e.to_string())?
                    == 0
                {
                    break Ok(());
                }

                line
            };
            if line.len() > 4096 {
                break Err("command exceeds 4096 bytes".into());
            }
            if line.trim().is_empty() {
                continue;
            }

            // Clap owns the same grammar and validation as argv.
            match parse_console_line(&line) {
                Ok(Some(Action::Local(Command::Quit))) => break Ok(()),
                Ok(Some(command)) => {
                    if let Err(error) = execute(command).await {
                        eprintln!("{error}");
                        if !interactive {
                            break Err(error);
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    error.print().map_err(|e| e.to_string())?;
                    if error.use_stderr() && !interactive {
                        break Err("invalid command".into());
                    }
                }
            }
        }
    }
}

impl Action {
    fn emits_json(&self) -> bool {
        matches!(
            self,
            Self::Local(Command::Schema { json: true, .. } | Command::Entities { json: true })
        )
    }
}
