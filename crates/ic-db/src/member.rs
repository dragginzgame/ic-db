//! Resolve a scalar member once and read it from a validated record span.

use crate::codec::FieldSpan;
use crate::{Error, FieldSchema, FieldType, IndexValue, TypeBody, codec::Decoder};

#[derive(Clone, Copy)]
pub(crate) struct RecordMember {
    fields: &'static [FieldSchema],
    position: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct ResolvedField {
    pub position: usize,
    pub member: Option<RecordMember>,
}

impl ResolvedField {
    pub fn direct(position: usize) -> Self {
        Self {
            position,
            member: None,
        }
    }

    pub fn resolve(entity: &crate::EntitySchema, path: &str) -> Result<Self, Error> {
        if path.len() > 64 + 1 + 64 {
            return Err(Error::InvalidQuery);
        }
        if path.contains('.') {
            return Self::resolve_member(entity, path).ok_or(Error::InvalidQuery);
        }
        entity
            .field_position(path)
            .map(Self::direct)
            .ok_or(Error::InvalidQuery)
    }

    pub fn resolve_member(entity: &crate::EntitySchema, path: &str) -> Option<Self> {
        let (position, member) = entity.record_member(path)?;

        Some(Self {
            position,
            member: Some(member),
        })
    }

    pub fn leaf(self, entity: &crate::EntitySchema) -> &'static FieldSchema {
        self.member
            .map_or(&entity.fields[self.position], |member| member.field())
    }

    pub fn matches_path(self, entity: &crate::EntitySchema, path: &str) -> bool {
        let parent = entity.fields[self.position].name;
        match self.member {
            Some(member) => path.split_once('.') == Some((parent, member.field().name)),
            None => path == parent,
        }
    }

    pub fn optional(self, entity: &crate::EntitySchema) -> bool {
        entity.fields[self.position].optional || self.member.is_some_and(|m| m.field().optional)
    }

    #[inline(always)]
    pub fn read<'a>(
        &self,
        entity: &crate::EntitySchema,
        bytes: &'a [u8],
        values: &[IndexValue<'a>],
        spans: &[FieldSpan],
    ) -> Result<IndexValue<'a>, Error> {
        self.with_value(entity, bytes, values, spans, |value, _| value)
    }

    #[inline(always)]
    pub fn with_value<'a, R>(
        &self,
        entity: &crate::EntitySchema,
        bytes: &'a [u8],
        values: &[IndexValue<'a>],
        spans: &[FieldSpan],
        apply: impl FnOnce(IndexValue<'a>, bool) -> R,
    ) -> Result<R, Error> {
        let optional = entity.fields[self.position].optional;
        if let Some(member) = self.member {
            let value = member.read(spans[self.position].slice(bytes), optional)?;
            Ok(apply(value, optional || member.field().optional))
        } else {
            Ok(apply(values[self.position], optional))
        }
    }
}

impl RecordMember {
    pub(crate) fn resolve(parent: FieldType, name: &str) -> Result<Self, Error> {
        let FieldType::Named(link) = parent else {
            return Err(Error::InvalidQuery);
        };
        let TypeBody::Record(fields) = (link.definition)().body else {
            return Err(Error::InvalidQuery);
        };
        let position = fields
            .iter()
            .position(|f| f.name == name)
            .ok_or(Error::InvalidQuery)?;
        if !crate::key::supports(fields[position].value) {
            return Err(Error::InvalidQuery);
        }
        Ok(Self { fields, position })
    }

    pub(crate) fn position(&self) -> usize {
        self.position
    }

    pub(crate) fn field(&self) -> &'static FieldSchema {
        &self.fields[self.position]
    }

    pub(crate) fn read<'a>(&self, span: &'a [u8], optional: bool) -> Result<IndexValue<'a>, Error> {
        let mut reader = Decoder::new(span)?;
        if optional && !reader.boolean()? {
            return Ok(IndexValue::Absent);
        }
        for sibling in &self.fields[..self.position] {
            reader.skip_field(sibling.value, sibling.optional)?;
        }
        let leaf = self.field();
        if leaf.optional && !reader.boolean()? {
            return Ok(IndexValue::Absent);
        }
        IndexValue::read(&mut reader, leaf.value)
    }
}
