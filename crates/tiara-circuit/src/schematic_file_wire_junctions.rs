//! Expose newly connected interior vertices as endpoints in native wire records.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Error, NativeRecord, WIRE_RECORD_TAG, WireKind, wire_ids, wire_point_data,
    wire_record_with_points,
};

type Vertex = [u8; 4];

pub(super) fn split_added(
    original: &[NativeRecord],
    records: &mut Vec<NativeRecord>,
    new_records: &mut Vec<usize>,
) -> Result<(), Error> {
    let mut junctions = contacts(records)?;
    junctions.retain(|_, neighbors| neighbors.len() >= 3);
    if junctions.is_empty() {
        return Ok(());
    }

    // Imported circuits can already use shared interior vertices. Preserve
    // their physical records unless the edit adds a connection at the vertex.
    let original_contacts = contacts(original)?;
    junctions.retain(|vertex, neighbors| {
        original_contacts
            .get(vertex)
            .is_none_or(|original| !neighbors.is_subset(original))
    });
    if junctions.is_empty() {
        return Ok(());
    }

    let prior_new_records = std::mem::take(new_records);
    for (index, record) in std::mem::take(records).into_iter().enumerate() {
        if prior_new_records.binary_search(&index).is_ok() {
            new_records.push(records.len());
        }
        if record.tag == WIRE_RECORD_TAG {
            let (points, tail) = wire_point_data(&record.data)?;
            let bus = wire_ids::kind(&record) == WireKind::Bus;
            let mut start = 0;
            let first = points.first_chunk::<4>();
            let last = points.last_chunk::<4>();
            let mut previous = first;
            for (index, vertex) in points.as_chunks::<4>().0.iter().enumerate().skip(1) {
                let vertex = vertex.first_chunk::<4>();
                let cut = index * 4;
                if vertex != first
                    && vertex != last
                    && vertex != previous
                    && vertex.is_some_and(|vertex| junctions.contains_key(&(*vertex, bus)))
                {
                    records.push(wire_record_with_points(
                        &record,
                        &points[start..cut + 4],
                        tail,
                    )?);
                    // The first piece keeps the source ID. Each later piece
                    // starts at the same vertex and requires its own identity.
                    new_records.push(records.len());
                    start = cut;
                }
                previous = vertex;
            }
            if start != 0 {
                records.push(wire_record_with_points(&record, &points[start..], tail)?);
                continue;
            }
        }
        records.push(record);
    }
    Ok(())
}

type Contacts = BTreeMap<(Vertex, bool), BTreeSet<Vertex>>;

fn contacts(records: &[NativeRecord]) -> Result<Contacts, Error> {
    let mut contacts = Contacts::new();
    for record in records
        .iter()
        .filter(|record| record.tag == WIRE_RECORD_TAG)
    {
        let (points, _) = wire_point_data(&record.data)?;
        let bus = wire_ids::kind(record) == WireKind::Bus;
        // Compare coordinates in native eighth-grid units. A visual crossing
        // has no pair of consecutive vertices meeting at the crossing point.
        let mut vertices = points.as_chunks::<4>().0.iter();
        let Some(mut from) = vertices.next() else {
            continue;
        };
        for to in vertices {
            if from != to {
                contacts.entry((*from, bus)).or_default().insert(*to);
                contacts.entry((*to, bus)).or_default().insert(*from);
            }
            from = to;
        }
    }
    Ok(contacts)
}
