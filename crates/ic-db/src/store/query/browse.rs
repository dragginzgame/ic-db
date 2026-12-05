//! Read-only, schema-driven pages from one admitted store.
use super::{Database, Decoder, Error, Memory, Projection, QueryCursor, Request};
use crate::codec::FieldSpan;
use crate::primary::{KeyComponent, RowKey};
use crate::{FieldSchema, FieldType, IndexValue, TypeBody};

/// Application-owned exposure rule for one entity in an already selected store.
/// Only named top-level fields are returned. Allowing a structured field exposes its contents.
pub struct BrowseEntity<'a> {
    /// Store-local qualified entity name.
    pub entity: &'a str,
    /// Visible fields, including every primary-key component carried by a continuation.
    pub fields: &'a [&'a str],
}

/// Start a live page, resume a prior one, or select one complete primary key in schema order.
pub enum BrowseFrom<'a> {
    /// Page in ascending primary-key order.
    After(Option<&'a QueryCursor>),
    /// One exact scalar or composite primary key.
    Key(&'a [IndexValue<'a>]),
}

impl<'a> From<Option<&'a QueryCursor>> for BrowseFrom<'a> {
    fn from(after: Option<&'a QueryCursor>) -> Self {
        Self::After(after)
    }
}

#[derive(Clone, Copy)]
pub(super) struct BrowseFields {
    pub(super) visible: u32,
    pub(super) primary: u32,
}

impl BrowseFields {
    // Four bytes per row identify omitted fields in canonical schema positions.
    // Prioritize key fields, then keep whole values in canonical order.
    pub(super) fn fit_fields(
        self,
        spans: &[FieldSpan],
        budget: usize,
    ) -> Result<(u32, usize), Error> {
        let limit = budget.checked_sub(4).ok_or(Error::Limit)?;
        let mut used = 0;
        let mut keep = 0;
        for i in super::set_bit_positions(self.primary)
            .chain(super::set_bit_positions(self.visible & !self.primary))
        {
            let bytes = spans[i].len();
            if bytes <= limit - used {
                keep |= 1 << i;
                used += bytes;
            }
        }
        Ok((keep, used))
    }
}

/// One page of visible fields, in primary-key order.
pub struct BrowsePage {
    columns: Vec<&'static FieldSchema>,
    mask: u32,
    rows: Vec<Vec<u8>>,
    /// Fingerprint of the store used to admit this page.
    pub fingerprint: [u8; 32],
    /// Resume the same live traversal. Only absence proves exhaustion.
    pub next: Option<QueryCursor>,
}

/// A native view of one validated field. The schema supplies its declared type.
/// Text and binary scalars borrow the page. Record members follow schema order.
#[non_exhaustive]
#[derive(Debug, PartialEq)]
pub enum BrowseValue<'a> {
    /// Visible field omitted because its complete value exceeds the row budget.
    Truncated,
    /// Primitive, checked scalar, or absent optional field.
    Scalar(IndexValue<'a>),
    /// List or set in stored order.
    Sequence(Vec<Self>),
    /// Map entries in key order.
    Map(Vec<(Self, Self)>),
    /// Named record in canonical member order.
    Record(Vec<Self>),
    /// Variant name and optional payload.
    Variant(&'static str, Option<Box<Self>>),
}

impl BrowsePage {
    /// Visible columns in canonical schema order.
    #[must_use]
    pub fn columns(&self) -> &[&'static FieldSchema] {
        &self.columns
    }

    /// Decode the visible values in each row. Text and blobs borrow this page.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = Result<Vec<BrowseValue<'_>>, Error>> {
        self.rows.iter().map(|bytes| {
            let (fields, omitted) = bytes.split_last_chunk::<4>().ok_or(Error::Corrupt)?;
            let omitted = u32::from_le_bytes(*omitted);
            let mut reader = Decoder::new(fields)?;
            let values = self
                .columns
                .iter()
                .zip(super::set_bit_positions(self.mask))
                .map(|(field, pos)| {
                    if omitted & (1u32 << pos) != 0 {
                        Ok(BrowseValue::Truncated)
                    } else {
                        read_value(&mut reader, field.value, field.optional)
                    }
                })
                .collect::<Result<_, _>>()?;
            reader.finish()?;
            Ok(values)
        })
    }
}

fn read_fields<'a>(
    reader: &mut Decoder<'a>,
    fields: impl Iterator<Item = &'static FieldSchema>,
) -> Result<Vec<BrowseValue<'a>>, Error> {
    fields
        .map(|field| read_value(reader, field.value, field.optional))
        .collect()
}

// The executor already validated the entire row, including nested collection,
// ordering and recursion bounds. Decode only the projected bytes here.
fn read_value<'a>(
    reader: &mut Decoder<'a>,
    ty: FieldType,
    optional: bool,
) -> Result<BrowseValue<'a>, Error> {
    if optional && !reader.boolean()? {
        return Ok(BrowseValue::Scalar(IndexValue::Absent));
    }
    let sequence = |reader: &mut Decoder<'a>, item| -> Result<_, Error> {
        (0..reader.nat32()?)
            .map(|_| read_value(reader, item, false))
            .collect::<Result<_, _>>()
            .map(BrowseValue::Sequence)
    };
    match ty {
        FieldType::List { item, .. } => sequence(reader, *item),
        FieldType::Named(link) => match &(link.definition)().body {
            TypeBody::Wrapped(inner) => read_value(reader, *inner, false),
            TypeBody::Checked(_) => IndexValue::read(reader, ty).map(BrowseValue::Scalar),
            TypeBody::Record(fields) => read_fields(reader, fields.iter()).map(BrowseValue::Record),
            TypeBody::Set { item, .. } => sequence(reader, *item),
            TypeBody::Map { key, value, .. } => (0..reader.nat32()?)
                .map(|_| {
                    Ok((
                        read_value(reader, *key, false)?,
                        read_value(reader, value.value, value.optional)?,
                    ))
                })
                .collect::<Result<_, _>>()
                .map(BrowseValue::Map),
            TypeBody::Enum(variants) => {
                let variant = variants
                    .get(usize::from(reader.nat8()?))
                    .ok_or(Error::Corrupt)?;
                let payload = variant
                    .payload
                    .map(|p| read_value(reader, p.value, p.optional).map(Box::new))
                    .transpose()?;
                Ok(BrowseValue::Variant(variant.name, payload))
            }
        },
        _ => IndexValue::read(reader, ty).map(BrowseValue::Scalar),
    }
}

impl<M: Memory> Database<M> {
    /// Browse an allowed entity in this store, using ordinary primary traversal and cursor validation.
    /// The host supplies the trusted policy on every call. The byte budget counts projected
    /// database values, including field framing and four marker bytes per row. Row and byte limits can change between pages.
    /// # Errors
    /// Unlisted and unknown entities both return `UnknownEntity`. Invalid or duplicate rules,
    /// unknown columns and hidden primary keys refuse. Ordinary query limits and errors apply,
    /// including `Limit` if the four-byte field bitmap cannot fit.
    pub fn browse_page<'a>(
        &self,
        policy: &[BrowseEntity<'_>],
        name: &str,
        from: impl Into<BrowseFrom<'a>>,
        rows: usize,
        bytes: usize,
    ) -> Result<BrowsePage, Error> {
        let mut rules = policy.iter().filter(|rule| rule.entity == name);
        let rule = rules.next().ok_or(Error::UnknownEntity)?;
        let entity = self
            .schema
            .entity_by_name(name)
            .ok_or(Error::UnknownEntity)?;
        if rules.next().is_some() || rule.fields.len() > entity.fields.len() {
            return Err(Error::InvalidQuery);
        }
        let mut mask = 0;
        let mut columns = Vec::new();
        for (i, field) in entity.fields.iter().enumerate() {
            if rule.fields.contains(&field.name) {
                mask |= 1 << i;
                columns.push(field);
            }
        }
        let primary = entity.primary_mask();
        if columns.len() != rule.fields.len() || mask & primary != primary {
            return Err(Error::InvalidQuery);
        }
        let from = from.into();
        if bytes < 4 {
            return Err(Error::Limit);
        }
        let request = Request {
            cursor: match from {
                BrowseFrom::After(after) => after,
                BrowseFrom::Key(_) => None,
            },
            rows,
            bytes,
            ..Request::default()
        };
        let page = observe!(query, {
            let plan = super::Plan::admit(
                entity,
                &request,
                self.schema.fingerprint(),
                self.incarnation,
                Some(Projection::Browse(BrowseFields {
                    visible: mask,
                    primary,
                })),
                super::PlanOutput::Rows,
            )?;
            let bounds = match from {
                BrowseFrom::After(_) => super::range::bounds(entity, &request, &plan)?,
                BrowseFrom::Key(parts) => {
                    if parts.len() != entity.primary_key.len() {
                        return Err(Error::InvalidOperand);
                    }
                    let mut parts = parts.iter();
                    let identity = RowKey::from_fields(entity.primary_key, |name| {
                        let field = entity.field_by_name(name).ok_or(Error::InvalidSchema)?;
                        let &value = parts.next().ok_or(Error::InvalidOperand)?;
                        value.admit(field.value, false)?;
                        KeyComponent::from_index(value)
                    })?;
                    let key = super::super::row_key(entity.id, identity);
                    Some((
                        std::ops::Bound::Included(key.clone()),
                        std::ops::Bound::Included(key),
                    ))
                }
            };
            super::execute_inner(
                &self.map,
                entity,
                &request,
                &plan,
                bounds,
                super::ScanTask::Rows,
            )
        })?;
        Ok(BrowsePage {
            columns,
            mask,
            rows: page.rows,
            fingerprint: self.schema.fingerprint(),
            next: page.next,
        })
    }
}
