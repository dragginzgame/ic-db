//! Resolve a scalar member once and read it from a validated record span.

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
            let (position, member) = entity.record_member(path).ok_or(Error::InvalidQuery)?;
            Ok(Self {
                position,
                member: Some(member),
            })
        } else {
            entity
                .field_position(path)
                .map(Self::direct)
                .ok_or(Error::InvalidQuery)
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
        spans: &[(u16, u16)],
    ) -> Result<IndexValue<'a>, Error> {
        if let Some(member) = self.member {
            let (start, end) = spans[self.position];
            member.read(
                &bytes[usize::from(start)..usize::from(end)],
                entity.fields[self.position].optional,
            )
        } else {
            Ok(values[self.position])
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
            if !sibling.optional || reader.boolean()? {
                reader.skip(sibling.value)?;
            }
        }
        let leaf = self.field();
        if leaf.optional && !reader.boolean()? {
            return Ok(IndexValue::Absent);
        }
        IndexValue::read(&mut reader, leaf.value)
    }
}
