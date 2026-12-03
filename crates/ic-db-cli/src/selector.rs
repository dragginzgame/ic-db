//! The output selector grammar shared by the console and its fixture.
use std::{fmt, str::FromStr};

/// Operation requested by a fixture selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Count rows or present field values.
    Count,
    /// Test for a matching row.
    Exists,
    /// Return distinct values.
    Distinct,
    /// Count distinct values.
    DistinctCount,
    /// Sum values.
    Sum,
    /// Average values.
    Avg,
    /// Minimum present value.
    Min,
    /// Maximum present value.
    Max,
    /// Compute count, sum and average.
    Summary,
}

/// A row projection or an optionally grouped aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixtureSelect<S = String> {
    /// Project the selected fixture fields.
    Rows(S),
    /// Aggregate across matching rows.
    Scalar(Operation, Option<S>),
    /// Aggregate separately for each group key.
    Grouped(S, Operation, Option<S>),
}

impl FixtureSelect {
    /// Borrow the names when matching a selection against an entity.
    #[must_use]
    pub fn as_ref(&self) -> FixtureSelect<&str> {
        match self {
            Self::Rows(fields) => FixtureSelect::Rows(fields),
            Self::Scalar(op, field) => FixtureSelect::Scalar(*op, field.as_deref()),
            Self::Grouped(group, op, field) => FixtureSelect::Grouped(group, *op, field.as_deref()),
        }
    }

    /// Whether this selection returns individual rows.
    #[must_use]
    pub fn is_rows(&self) -> bool {
        matches!(self, Self::Rows(_))
    }
}

impl FromStr for FixtureSelect {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        use Operation::*;
        if matches!(
            text,
            "full"
                | "id"
                | "id,amount"
                | "category"
                | "title"
                | "note"
                | "value"
                | "maybe"
                | "payload"
                | "optional"
        ) {
            return Ok(Self::Rows(text.into()));
        }
        let (group, expr) = text
            .split_once(',')
            .map_or((None, text), |(g, e)| (Some(g), e));
        let (name, field) = expr
            .split_once(':')
            .map_or((expr, None), |(n, f)| (n, Some(f)));
        let op = match name {
            "count" => Count,
            "exists" if field.is_none() && group.is_none() => Exists,
            "distinct" if field.is_some() => Distinct,
            "distinct-count" if field.is_some() => DistinctCount,
            "sum" if field.is_some() => Sum,
            "avg" if field.is_some() => Avg,
            "min" if field.is_some() => Min,
            "max" if field.is_some() => Max,
            "summary" if field.is_some() => Summary,
            _ => return Err(format!("unsupported projection or aggregate '{text}'")),
        };
        for part in group.into_iter().chain(field) {
            if part.is_empty() || !part.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric()) {
                return Err(format!("invalid selector field '{part}'"));
            }
        }
        let field = field.map(String::from);
        Ok(match group {
            None => Self::Scalar(op, field),
            Some(name) => Self::Grouped(name.into(), op, field),
        })
    }
}

impl fmt::Display for FixtureSelect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Operation::*;
        let (op, field) = match self {
            Self::Rows(fields) => return f.write_str(fields),
            Self::Scalar(op, field) => (op, field),
            Self::Grouped(group, op, field) => {
                write!(f, "{group},")?;
                (op, field)
            }
        };
        let name = match op {
            Count => "count",
            Exists => "exists",
            Distinct => "distinct",
            DistinctCount => "distinct-count",
            Sum => "sum",
            Avg => "avg",
            Min => "min",
            Max => "max",
            Summary => "summary",
        };
        f.write_str(name)?;
        if let Some(field) = field {
            write!(f, ":{field}")?;
        }
        Ok(())
    }
}

// Preserve the fixture protocol's single string field on the wire.
impl serde::Serialize for FixtureSelect {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for FixtureSelect {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
