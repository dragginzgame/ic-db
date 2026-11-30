//! SQLite reference for scalar queries and compound unique lookups.
use ic_db::design::prelude::*;
use ic_db::{Batch, Comparison, Database, SortDirection};
use ic_storage::{
    AllocationGrants, GenericAllocationPolicy, MemoryAuthority, MemoryRequest, MemoryRuntime,
    SealedDeclarationSnapshot, StableKey, VectorMemory,
};
use rusqlite::{Connection, params};

#[entity(store = crate::TestStore, pk(field="id"),index(fields=["category","id"]),fields(
    field(name="id",value(item(prim="Nat64"))),field(name="category",value(item(prim="Nat64"))),
    field(name="amount",value(item(prim="Nat64")))))]
struct Entry {}
#[record(fields(field(name = "category", value(item(prim = "Nat64")))))]
struct Category {}
#[record(fields(field(name = "amount", value(item(prim = "Nat64")))))]
struct Amount {}

type Row = (u64, u64, u64);
#[derive(Debug, PartialEq)]
enum ResultSet {
    Rows(Vec<Row>),
    Count(u64),
    Groups(Vec<(u64, u64)>),
}
#[derive(Clone, Copy)]
enum Read {
    Lookup(u64),
    Prefix(u64),
    Count(Option<u64>),
    List(u8, u64, u64, usize),
    Group(u8, Option<u64>, u64),
}

impl Read {
    fn name(self) -> String {
        match self {
            Self::Lookup(id) => format!("lookup-{id}"),
            Self::Prefix(c) => format!("prefix-{c}"),
            Self::Count(c) => format!("count-{}", category_label(c)),
            Self::List(m, c, v, n) => format!("listing-{m}-c{c}-min{v}-limit{n}"),
            Self::Group(m, c, v) => format!("group-{m}-c{}-min{v}", category_label(c)),
        }
    }
}
fn category_label(c: Option<u64>) -> String {
    c.map_or_else(|| "all".into(), |n| n.to_string())
}

fn cases(n: u64) -> Vec<Read> {
    let mut out = Vec::new();
    for id in [1, n / 2, n, n + 1] {
        out.push(Read::Lookup(id));
    }
    for c in [0, 3, 99] {
        out.push(Read::Prefix(c));
    }
    for c in [None, Some(0), Some(3), Some(99)] {
        out.push(Read::Count(c));
    }
    for m in 0..4 {
        let cats: &[u64] = if m == 2 { &[0] } else { &[0, 3, 99] };
        for &c in cats {
            for v in [0, 500, 950, 1001] {
                for n in [1, 8, 32] {
                    out.push(Read::List(m, c, v, n));
                }
            }
        }
    }
    for c in [None, Some(0), Some(3), Some(99)] {
        for v in [0, 500, 950, 1001] {
            for m in 0..4 {
                out.push(Read::Group(m, c, v));
            }
        }
    }
    assert_eq!(out.len(), 195);
    out
}

fn ic_read(db: &Database, case: Read) -> ResultSet {
    let rows = |items: Vec<Entry>| {
        ResultSet::Rows(
            items
                .into_iter()
                .map(|r| (r.id, r.category, r.amount))
                .collect(),
        )
    };
    let q = db.query::<Entry>().work_limit(512);
    match case {
        Read::Lookup(id) => rows(db.get::<Entry>(id).unwrap().into_iter().collect()),
        Read::Prefix(c) => rows(
            db.index_prefix::<Entry>("category,id", &[c.into()], 10)
                .unwrap(),
        ),
        Read::Count(None) => ResultSet::Count(db.cardinality::<Entry>().unwrap()),
        Read::Count(Some(c)) => ResultSet::Count(
            q.using_index("category,id", &[c.into()])
                .filter("category", Comparison::Eq, c)
                .count_validated()
                .unwrap()
                .value,
        ),
        Read::List(m, c, v, n) => {
            let q = q
                .filter(
                    "category",
                    if m == 2 {
                        Comparison::Ge
                    } else {
                        Comparison::Eq
                    },
                    c,
                )
                .filter("amount", Comparison::Ge, v)
                .limit(n);
            let q = match m {
                0 => q.order_by(&["id"]),
                1 => q.order_by(&["id"]).descending(),
                2 => q.order_by(&["category", "id"]),
                3 => q.order_by(&[
                    ("amount", SortDirection::Descending),
                    ("id", SortDirection::Ascending),
                ]),
                _ => unreachable!(),
            };
            rows(q.fetch().unwrap().rows)
        }
        Read::Group(m, c, v) => {
            let q = q
                .filter(
                    "category",
                    if c.is_some() {
                        Comparison::Eq
                    } else {
                        Comparison::Ge
                    },
                    c.unwrap_or(0),
                )
                .filter("amount", Comparison::Ge, v);
            if m == 0 {
                return ResultSet::Groups(
                    q.group_count::<Category>()
                        .unwrap()
                        .value
                        .into_iter()
                        .map(|r| (r.key.category, r.count))
                        .collect(),
                );
            }
            let groups = match m {
                1 => q.group_sum::<Category, Amount>(),
                2 => q.group_min::<Category, Amount>(),
                3 => q.group_max::<Category, Amount>(),
                _ => unreachable!(),
            }
            .unwrap()
            .value;
            ResultSet::Groups(
                groups
                    .into_iter()
                    .map(|r| (r.key.category, r.value.unwrap().amount))
                    .collect(),
            )
        }
    }
}

struct Sql {
    text: String,
    args: Vec<i64>,
}
impl Sql {
    fn new(case: Read) -> Self {
        let fields = "SELECT id,category,amount FROM entry";
        let (text, args) = match case {
            Read::Lookup(id) => (format!("{fields} WHERE id=?"), vec![id as i64]),
            Read::Prefix(c) => (
                format!("{fields} WHERE category=? ORDER BY id LIMIT 10"),
                vec![c as i64],
            ),
            Read::Count(None) => ("SELECT count(*) FROM entry".into(), vec![]),
            Read::Count(Some(c)) => (
                "SELECT count(*) FROM entry WHERE category=?".into(),
                vec![c as i64],
            ),
            Read::List(m, c, v, n) => {
                let order = ["id", "id DESC", "category,id", "amount DESC,id"][m as usize];
                let cmp = if m == 2 { ">=" } else { "=" };
                (
                    format!("{fields} WHERE category{cmp}? AND amount>=? ORDER BY {order} LIMIT ?"),
                    vec![c as i64, v as i64, n as i64],
                )
            }
            Read::Group(m, c, v) => {
                let agg = ["count(*)", "sum(amount)", "min(amount)", "max(amount)"][m as usize];
                let cmp = if c.is_some() { "=" } else { ">=" };
                (
                    format!(
                        "SELECT category,{agg} FROM entry WHERE category{cmp}? AND amount>=? GROUP BY category ORDER BY category"
                    ),
                    vec![c.unwrap_or(0) as i64, v as i64],
                )
            }
        };
        Self { text, args }
    }

    fn run(&self, db: &Connection, case: Read) -> ResultSet {
        let mut stmt = db.prepare(&self.text).unwrap();
        let mut rs = stmt.query(rusqlite::params_from_iter(&self.args)).unwrap();
        let mut rows = Vec::new();
        let mut groups = Vec::new();
        while let Some(r) = rs.next().unwrap() {
            let get = |i| u64::try_from(r.get::<_, i64>(i).unwrap()).unwrap();
            match case {
                Read::Group(..) => groups.push((get(0), get(1))),
                Read::Count(_) => return ResultSet::Count(get(0)),
                _ => rows.push((get(0), get(1), get(2))),
            }
        }
        if matches!(case, Read::Group(..)) {
            ResultSet::Groups(groups)
        } else {
            ResultSet::Rows(rows)
        }
    }
}

fn create_ic(schema: Schema) -> Database {
    let mut host = MemoryRuntime::new(VectorMemory::default()).unwrap();
    let key = "bench.native.v1";
    host.bootstrap(
        &SealedDeclarationSnapshot::new(vec![MemoryRequest::new("bench", key).unwrap()]).unwrap(),
        &AllocationGrants::new(vec![MemoryAuthority::new("bench", "bench.").unwrap()]).unwrap(),
        &GenericAllocationPolicy,
    )
    .unwrap();
    Database::create(
        host.open_memory(&StableKey::parse(key).unwrap()).unwrap(),
        schema,
        [41; 16],
    )
    .unwrap()
}

fn write_ic(db: &mut Database, r: Row, insert: bool) {
    let mut batch = Batch::new();
    let row = Entry {
        id: r.0,
        category: r.1,
        amount: r.2,
    };
    if insert {
        batch.insert(&row).unwrap()
    } else {
        batch.replace(&row).unwrap()
    };
    db.commit(batch).unwrap();
}

fn write_sql(db: &Connection, r: Row, insert: bool) {
    let sql = if insert {
        "INSERT INTO entry VALUES (?1,?2,?3)"
    } else {
        "UPDATE entry SET category=?2, amount=?3 WHERE id=?1"
    };
    assert_eq!(
        db.execute(sql, params![r.0 as i64, r.1 as i64, r.2 as i64])
            .unwrap(),
        1
    );
}

#[test]
fn native_matrix() {
    for skew in [false, true] {
        let mut ic = create_ic(Schema::new(&[Entry::SCHEMA]).unwrap());
        let sql = Connection::open_in_memory().unwrap();
        sql.execute_batch("CREATE TABLE entry(id INTEGER PRIMARY KEY,category INTEGER NOT NULL,amount INTEGER NOT NULL); CREATE INDEX category_id ON entry(category,id)").unwrap();
        let row = |id| {
            (
                id,
                if skew && id % 16 < 13 { 0 } else { id % 4 },
                (id * 37 % 101) * 10,
            )
        };
        let mut existing = 0;
        for n in [32, 128, 511] {
            for id in existing + 1..=n {
                write_ic(&mut ic, row(id), true);
                write_sql(&sql, row(id), true);
            }
            existing = n;
            for case in cases(n) {
                assert_eq!(
                    ic_read(&ic, case),
                    Sql::new(case).run(&sql, case),
                    "skew={skew} rows={n} {}",
                    case.name()
                );
            }
            let original = row(n);
            for category in [original.1, original.1 + 1] {
                let replacement = (n, category, original.2 + 1);
                write_ic(&mut ic, replacement, false);
                write_sql(&sql, replacement, false);
                for case in [Read::Lookup(n), Read::Count(Some(category))] {
                    assert_eq!(ic_read(&ic, case), Sql::new(case).run(&sql, case));
                }
                write_ic(&mut ic, original, false);
                write_sql(&sql, original, false);
            }
        }
    }
}

#[test]
fn compound_equality_lookup() {
    #[entity(store = crate::TestStore, pk(field="id"),index(fields=["issuer","subject"],unique),fields(
        field(name="id",value(item(prim="Nat64"))),
        field(name="issuer",value(item(prim="Principal"))),
        field(name="subject",value(item(prim="Principal")))))]
    struct Route {}
    #[record(fields(field(name = "id", value(item(prim = "Nat64")))))]
    struct RouteId {}
    #[record(fields(field(name = "subject", value(item(prim = "Principal")))))]
    struct RouteSubject {}

    let mut ic = create_ic(Schema::new(&[Route::SCHEMA]).unwrap());
    let mut batch = Batch::new();
    for (id, issuer, subject) in [(9, 1, 2), (3, 1, 3), (6, 2, 2)] {
        batch
            .insert(&Route {
                id,
                issuer: ic_db::Principal::from_slice(&[issuer]),
                subject: ic_db::Principal::from_slice(&[subject]),
            })
            .unwrap();
    }
    ic.commit(batch).unwrap();
    for (issuer, subject, minimum, expected) in [
        (1_u8, 2_u8, None::<u64>, Some(9)),
        (1, 3, None, Some(3)),
        (2, 2, None, Some(6)),
        (2, 3, None, None),
        (1, 2, Some(8), Some(9)),
        (1, 2, Some(10), None),
    ] {
        for (reverse, ordered) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut terms = [("issuer", issuer), ("subject", subject)];
            if reverse {
                terms.reverse();
            }
            let query = || {
                let mut q = ic.query::<Route>();
                for (field, value) in terms {
                    q = q.eq(field, ic_db::Principal::from_slice(&[value]));
                }
                if let Some(minimum) = minimum {
                    q = q.filter("id", Comparison::Ge, minimum);
                }
                if ordered {
                    q = q.order_by(&["id"]).descending();
                }
                q.work_limit(1)
            };
            assert_eq!(query().first().unwrap().map(|row| row.id), expected);
            let projected = query().fetch_as::<RouteId>().unwrap();
            assert_eq!(
                projected.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
                expected.into_iter().collect::<Vec<_>>()
            );
            assert!(projected.examined <= 1 && projected.next.is_none());
        }
    }

    for (issuer, order, expected) in [
        (1_u8, Route::SUBJECT, &[2_u8, 3][..]),
        (2, Route::SUBJECT, &[2][..]),
        (3, Route::SUBJECT, &[][..]),
        (1, Route::ID, &[3, 2][..]),
    ] {
        let expected: Vec<_> = expected.iter().map(std::slice::from_ref).collect();
        let mut after = None;
        let mut subjects = Vec::new();
        let mut empty_continued = 0;
        for _ in 0..=3 {
            let mut query = ic
                .query::<Route>()
                .eq(Route::ISSUER, ic_db::Principal::from_slice(&[issuer]))
                .order_asc(order)
                .distinct()
                .work_limit(1)
                .limit(1);
            if let Some(cursor) = &after {
                query = query.after(cursor);
            }
            let page = query.fetch_as::<RouteSubject>().unwrap();
            assert!(page.examined <= 1 && page.rows.len() <= 1);
            if page.rows.is_empty() && page.next.is_some() {
                empty_continued += 1;
            }
            subjects.extend(page.rows.into_iter().map(|row| row.subject));
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        assert!(after.is_none());
        if order == Route::ID {
            // ID 6 belongs to another issuer, between the two matching routes.
            assert_eq!(empty_continued, 1);
        }
        assert_eq!(
            subjects
                .iter()
                .map(|key| key.as_slice())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

/// Logical owner of the TestStore allocation.
#[canister]
pub struct TestCanister {}

/// Store using the existing fixture.records.v1 allocation key.
#[store(canister = TestCanister, key = "fixture.records.v1")]
pub struct TestStore {}
