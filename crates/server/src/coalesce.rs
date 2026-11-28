//! Per-connection delta coalescing.
//!
//! Changes from the world broadcast accumulate in [`Pending`] (latest state per id wins) and are
//! flushed once per tick into one Delta, filtered to the subscription's [`Area`]. `known` is the
//! set of ids the client currently holds, so an entity that leaves the area turns into a removal
//! and one the client never had is never mentioned.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use itaverso_proto::live::Entity;

use crate::{viewport::Area, world::Change};

#[derive(Default, Debug)]
pub struct Pending {
    changes: HashMap<u64, Option<Arc<Entity>>>,
}

/// One tick's worth of changes for one client, sorted by id.
#[derive(Debug, Default, PartialEq)]
pub struct DeltaParts {
    pub upserts: Vec<Arc<Entity>>,
    pub removals: Vec<u64>,
}

impl Pending {
    pub fn push(&mut self, change: Change) {
        self.changes.insert(change.id, change.entity);
    }

    pub fn clear(&mut self) {
        self.changes.clear();
    }

    pub fn len(&self) -> usize {
        self.changes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Drains the pending changes into what this client must be told, updating `known`.
    /// Returns `None` when there is nothing to send.
    pub fn flush(&mut self, area: &Area, known: &mut HashSet<u64>) -> Option<DeltaParts> {
        let mut out = DeltaParts::default();
        for (id, entity) in self.changes.drain() {
            match entity {
                Some(e) if area.contains(&e) => {
                    known.insert(id);
                    out.upserts.push(e);
                }
                // Moved out of the area, or left the world.
                _ => {
                    if known.remove(&id) {
                        out.removals.push(id);
                    }
                }
            }
        }
        if out.upserts.is_empty() && out.removals.is_empty() {
            return None;
        }
        out.upserts.sort_by_key(|e| e.id);
        out.removals.sort_unstable();
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::tests::entity;
    use itaverso_proto::live::{Rect, Subscribe};

    fn area() -> Area {
        let sub = Subscribe {
            viewport: Some(Rect {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 1000.0,
                max_y: 1000.0,
            }),
            zoom: 8.0,
        };
        Area::from_subscribe(&sub, 1e6).unwrap()
    }

    fn up(id: u64, x: f32) -> Change {
        Change {
            id,
            entity: Some(Arc::new(entity(id, x, 500.0))),
        }
    }

    fn gone(id: u64) -> Change {
        Change { id, entity: None }
    }

    #[test]
    fn several_updates_in_one_tick_become_one_upsert_with_the_latest_state() {
        let mut p = Pending::default();
        let mut known = HashSet::new();
        for x in [10.0, 20.0, 30.0] {
            p.push(up(1, x));
        }
        let d = p.flush(&area(), &mut known).unwrap();
        assert_eq!(d.upserts.len(), 1);
        assert_eq!(d.upserts[0].pos.unwrap().x, 30.0);
        assert!(d.removals.is_empty());
        assert!(known.contains(&1));
        assert!(p.is_empty());
        assert_eq!(p.flush(&area(), &mut known), None, "drained");
    }

    #[test]
    fn leaving_the_area_is_a_removal_only_for_known_entities() {
        let mut p = Pending::default();
        let mut known = HashSet::from([1]);
        p.push(up(1, 5000.0)); // known, moves out
        p.push(up(2, 5000.0)); // never sent, stays out
        let d = p.flush(&area(), &mut known).unwrap();
        assert!(d.upserts.is_empty());
        assert_eq!(d.removals, [1]);
        assert!(known.is_empty());

        p.push(up(2, 6000.0));
        assert_eq!(
            p.flush(&area(), &mut known),
            None,
            "outside entities are never sent"
        );
    }

    #[test]
    fn removals_and_last_change_wins() {
        let mut p = Pending::default();
        let mut known = HashSet::from([1, 3]);
        p.push(up(1, 10.0));
        p.push(gone(1)); // updated then removed in the same tick
        p.push(gone(2)); // never known
        p.push(gone(3));
        p.push(up(3, 20.0)); // removed then re-added
        p.push(up(4, 30.0)); // new
        let d = p.flush(&area(), &mut known).unwrap();
        assert_eq!(d.removals, [1]);
        let ids: Vec<_> = d.upserts.iter().map(|e| e.id).collect();
        assert_eq!(ids, [3, 4]);
        assert_eq!(known, HashSet::from([3, 4]));
    }
}
