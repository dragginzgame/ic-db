//! Query-bound checkpoint payloads; the store owns only the enclosing bounded frame.

use super::{
    super::{
        Accumulator, DistinctKeys, EncodedValue, GroupOrder, GroupState, Groups,
        MAX_COMPARISON_KEY, MAX_DISTINCT_VALUES, MAX_STATE_BYTES, Reducer,
    },
    storage::{MAX_JOB_BYTES, Record},
};
use crate::store::query::{build_comparison_key, set_bit_positions};
use crate::{
    EntitySchema, Error, IndexValue,
    codec::{Decoder, Encoder, MAX_ROW_BYTES},
};

impl Accumulator<'_> {
    pub(super) fn restore(&mut self, entity: &EntitySchema, record: &Record) -> Result<(), Error> {
        match self {
            // Threshold evaluation is synchronous-only and has no admitted durable payload.
            Self::Until(_) => Err(Error::InvalidQuery),
            Self::Groups(groups) => groups.restore(entity, record),
            Self::Scalar(Reducer::Extremum {
                position, selected, ..
            }) => {
                *selected = restore_winner(&entity.fields[*position], record.count, &record.state)?;
                Ok(())
            }
            Self::Scalar(Reducer::Distinct {
                mask,
                seen,
                key_bytes,
            }) => {
                let mut reader = Decoder::with_byte_limit(&record.state, MAX_JOB_BYTES)?;
                (*seen, *key_bytes) = read_distinct(&mut reader, entity, *mask)?;
                if seen.len() as u64 != record.count {
                    return Err(Error::Corrupt);
                }

                reader.finish()
            }
            Self::Scalar(Reducer::Count { total, .. }) => {
                if record.state != [0; 32] {
                    return Err(Error::Corrupt);
                }
                *total = record.count;
                Ok(())
            }
            Self::Scalar(Reducer::Numeric(state)) => state.restore(record.count, &record.state),
        }
    }

    pub(super) fn checkpoint(&self) -> Result<(u64, Vec<u8>), Error> {
        Ok(match self {
            Self::Until(_) => return Err(Error::InvalidQuery),
            Self::Groups(groups) => groups.checkpoint()?,
            Self::Scalar(Reducer::Extremum { selected, .. }) => selected
                .as_ref()
                .map_or_else(|| (0, Vec::new()), |value| (1, value.record_bytes.clone())),
            Self::Scalar(Reducer::Distinct { seen, .. }) => {
                let mut writer = Encoder::with_byte_limit(MAX_JOB_BYTES);
                write_distinct(&mut writer, seen)?;

                (seen.len() as u64, writer.finish())
            }
            Self::Scalar(Reducer::Count { total, .. }) => (*total, vec![0; 32]),
            Self::Scalar(Reducer::Numeric(state)) => {
                state.with_checkpoint(|count, total| (count, total.to_vec()))
            }
        })
    }
}
fn restore_winner(
    field: &crate::FieldSchema,
    count: u64,
    bytes: &[u8],
) -> Result<Option<EncodedValue>, Error> {
    Ok(match count {
        0 if bytes.is_empty() => None,
        1 => {
            let mut reader = Decoder::new(bytes)?;
            if field.optional && !reader.boolean()? {
                return Err(Error::Corrupt);
            }
            let value = IndexValue::read(&mut reader, field.value)?;
            reader.finish()?;
            let key = value.component(field.optional);
            if key.len() > MAX_COMPARISON_KEY {
                return Err(Error::Corrupt);
            }

            Some(EncodedValue {
                comparison_key: key,
                record_bytes: bytes.to_vec(),
            })
        }
        _ => return Err(Error::Corrupt),
    })
}

impl Reducer {
    fn checkpoint_group(&self, writer: &mut Encoder) -> Result<u64, Error> {
        Ok(match self {
            Reducer::Distinct { seen, .. } => {
                write_distinct(writer, seen)?;
                seen.len() as u64
            }
            Reducer::Extremum { selected, .. } => {
                writer.boolean(selected.is_some())?;
                if let Some(value) = selected {
                    writer.bytes(&value.record_bytes)?;
                }
                u64::from(selected.is_some())
            }
            Reducer::Count { total, .. } => {
                writer.nat64(*total)?;
                *total
            }
            Reducer::Numeric(state) => state.with_checkpoint(|count, total| {
                writer.nat64(count)?;
                writer.bytes(total)?;
                Ok::<_, Error>(count)
            })?,
        })
    }

    fn restore_group(
        &mut self,
        reader: &mut Decoder<'_>,
        entity: &EntitySchema,
    ) -> Result<u64, Error> {
        match self {
            Self::Distinct {
                mask,
                seen,
                key_bytes,
            } => {
                (*seen, *key_bytes) = read_distinct(reader, entity, *mask)?;
                if seen.is_empty() {
                    return Err(Error::Corrupt);
                }

                Ok(seen.len() as u64)
            }
            Self::Extremum {
                position, selected, ..
            } => {
                let present = reader.boolean()?;
                if !present && !entity.fields[*position].optional {
                    return Err(Error::Corrupt);
                }
                let winner = if present {
                    reader.blob_ref(MAX_ROW_BYTES)?
                } else {
                    &[]
                };
                let count = u64::from(present);
                *selected = restore_winner(&entity.fields[*position], count, winner)?;

                Ok(count)
            }
            Self::Count { presence, total } => {
                let count = reader.nat64()?;
                if count == 0 && presence.is_none() {
                    return Err(Error::Corrupt);
                }
                *total = count;
                Ok(count)
            }
            Self::Numeric(state) => {
                let count = reader.nat64()?;
                state.restore(count, reader.blob_ref(state.total_bytes())?)?;
                Ok(count)
            }
        }
    }
}
impl Groups {
    fn checkpoint(&self) -> Result<(u64, Vec<u8>), Error> {
        let mut writer = Encoder::with_byte_limit(MAX_JOB_BYTES);
        writer.nat8(self.rows.len() as u8)?;
        if self.selection.order == GroupOrder::FirstOccurrence {
            for bytes in self.first_occurrences()? {
                writer.bytes(bytes)?;
            }
            return Ok((self.rows.len() as u64, writer.finish()));
        }
        let mut count = 0_u64;
        // Store only original key-record bytes; reconstruct comparison keys through
        // the existing codec on resume, rather than persisting two key representations.
        for (bytes, reducer) in self.rows.values() {
            writer.bytes(bytes)?;
            let present = match reducer {
                GroupState::FirstSeen(_) => 1,
                GroupState::Measure(reducer) => reducer.checkpoint_group(&mut writer)?,
            };
            count = count.checked_add(present).ok_or(Error::Corrupt)?;
        }

        Ok((count, writer.finish()))
    }

    fn restore(&mut self, entity: &EntitySchema, record: &Record) -> Result<(), Error> {
        let mut reader = Decoder::with_byte_limit(&record.state, MAX_JOB_BYTES)?;
        let length = usize::from(reader.nat8()?);
        if length > self.max_keys() || length as u64 > record.meta.examined {
            return Err(Error::Corrupt);
        }
        let mut count = 0_u64;
        for position in 0..length {
            let bytes = reader.blob_ref(MAX_ROW_BYTES)?;
            let mut state = GroupState::new(self.initial.as_ref(), position as u8);
            let present = match &mut state {
                GroupState::FirstSeen(_) => 1,
                GroupState::Measure(reducer) => reducer.restore_group(&mut reader, entity)?,
            };
            count = count.checked_add(present).ok_or(Error::Corrupt)?;
            let mut fields = Decoder::new(bytes)?;
            let mut key = Vec::new();
            build_comparison_key(entity, self.mask, &mut key, |_, field| {
                if field.optional && !fields.boolean()? {
                    Ok(IndexValue::Absent)
                } else {
                    IndexValue::read(&mut fields, field.value)
                }
            })?;
            fields.finish()?;
            let key = key.into_boxed_slice();
            if self.selection.order != GroupOrder::FirstOccurrence
                && self
                    .rows
                    .last_key_value()
                    .is_some_and(|(previous, _)| *previous >= key)
            {
                return Err(Error::Corrupt);
            }
            let bytes = bytes.to_vec();
            self.state_bytes += key.len() + bytes.capacity() + state.retained_bytes();
            if self.state_bytes > MAX_STATE_BYTES {
                return Err(Error::Corrupt);
            }
            if self.rows.insert(key, (bytes, state)).is_some() {
                return Err(Error::Corrupt);
            }
        }
        reader.finish()?;
        if count != record.count {
            return Err(Error::Corrupt);
        }

        Ok(())
    }
}

fn write_distinct(writer: &mut Encoder, seen: &DistinctKeys) -> Result<(), Error> {
    writer.nat8(seen.len() as u8)?;
    for bytes in seen {
        writer.bytes(bytes)?;
    }

    Ok(())
}

fn read_distinct(
    reader: &mut Decoder<'_>,
    entity: &EntitySchema,
    mask: u32,
) -> Result<(DistinctKeys, usize), Error> {
    let count = usize::from(reader.nat8()?);
    if count > MAX_DISTINCT_VALUES {
        return Err(Error::Corrupt);
    }
    let mut seen = DistinctKeys::with_capacity(count);
    let mut key_bytes = 0;
    for _ in 0..count {
        let bytes = reader.blob_ref(MAX_COMPARISON_KEY)?;
        let mut remaining = bytes;
        for i in set_bit_positions(mask) {
            let field = &entity.fields[i];
            let component = crate::ValueSchema {
                value: field.value,
                optional: field.optional,
            };
            crate::key::consume_component(&mut remaining, component, false, Error::Corrupt)?;
        }
        if !remaining.is_empty()
            || seen
                .last()
                .is_some_and(|previous| previous.as_ref() >= bytes)
        {
            return Err(Error::Corrupt);
        }
        key_bytes += bytes.len();
        seen.push(Box::from(bytes));
    }

    Ok((seen, key_bytes))
}
