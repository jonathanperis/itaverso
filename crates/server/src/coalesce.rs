//! Delta coalescing and shared tick-batch caching.
//!
//! World mutations within a tick are coalesced once globally into a [`TickBatch`] (latest state
//! per id wins, sorted once by id). Each subscribed session filters the shared [`TickBatch`] to
//! its [`Area`] and `known` id set, reusing either the batch-wide serialized `Delta` template or
//! a per-subset deduplicated [`SeqFrame`] template with safe 8-byte in-place `seq` patching.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, OnceLock, RwLock},
};

use itaverso_proto::{
    SeqFrame,
    live::{Entity, Payload},
};

use crate::{viewport::Area, world::Change};

/// Maximum distinct subset templates cached per [`TickBatch`].
pub const MAX_SUBSET_CACHE_ENTRIES: usize = 64;

/// Maximum total serialized template bytes cached per [`TickBatch`] (256 KiB).
pub const MAX_SUBSET_CACHE_BYTES: usize = 256 * 1024;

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

/// One coalesced upsert inside a [`TickBatch`].
#[derive(Clone, Debug)]
pub struct TickUpsert {
    pub id: u64,
    pub change_seq: u64,
    pub entity: Arc<Entity>,
    pub global: bool,
}

/// One coalesced removal inside a [`TickBatch`].
#[derive(Clone, Copy, Debug)]
pub struct TickRemoval {
    pub id: u64,
    pub change_seq: u64,
}

/// Bounding box of all non-global upserts in a tick, enabling O(1) area containment checks.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    any_unbounded: bool,
}

impl Bounds {
    fn of(upserts: &[TickUpsert]) -> Option<Self> {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut any_non_global = false;
        let mut any_unbounded = false;

        for u in upserts {
            if u.global {
                continue;
            }
            any_non_global = true;
            let Some(p) = u.entity.pos else {
                any_unbounded = true;
                break;
            };
            if !p.x.is_finite() || !p.y.is_finite() {
                any_unbounded = true;
                break;
            }
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }

        any_non_global.then_some(Self {
            min_x,
            min_y,
            max_x,
            max_y,
            any_unbounded,
        })
    }

    #[inline]
    fn contained_in(&self, area: &Area) -> bool {
        !self.any_unbounded
            && self.min_x >= area.rect.min_x
            && self.max_x < area.rect.max_x
            && self.min_y >= area.rect.min_y
            && self.max_y < area.rect.max_y
    }

    #[inline]
    fn disjoint_from(&self, area: &Area) -> bool {
        !self.any_unbounded
            && (self.max_x < area.rect.min_x
                || self.min_x >= area.rect.max_x
                || self.max_y < area.rect.min_y
                || self.min_y >= area.rect.max_y)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum DeltaCacheKey {
    /// Zero-allocation canonical key when `batch.upserts.len() <= 64` and `removals` is empty.
    MaskNoRemovals(u64),
    /// Canonical key when `batch.upserts.len() <= 64` and `removals` is non-empty.
    MaskWithRemovals { mask: u64, removals: Vec<u64> },
    Lists {
        upserts: Vec<u64>,
        removals: Vec<u64>,
    },
}

impl DeltaCacheKey {
    fn removals_slice(&self) -> &[u64] {
        match self {
            Self::MaskNoRemovals(_) => &[],
            Self::MaskWithRemovals { removals, .. } | Self::Lists { removals, .. } => removals,
        }
    }
}

#[derive(Debug, Default)]
struct SubsetCache {
    entries: HashMap<DeltaCacheKey, Arc<SeqFrame>>,
    bytes: usize,
}

impl SubsetCache {
    fn get(&self, key: &DeltaCacheKey) -> Option<Arc<SeqFrame>> {
        self.entries.get(key).cloned()
    }

    fn insert_if_room(&mut self, key: DeltaCacheKey, frame: Arc<SeqFrame>) -> Arc<SeqFrame> {
        if let Some(existing) = self.entries.get(&key) {
            return existing.clone();
        }
        let frame_bytes = frame.as_bytes().len();
        if self.entries.len() < MAX_SUBSET_CACHE_ENTRIES
            && self.bytes.saturating_add(frame_bytes) <= MAX_SUBSET_CACHE_BYTES
        {
            self.bytes += frame_bytes;
            self.entries.insert(key, frame.clone());
        }
        frame
    }
}

/// One centrally coalesced server tick shared across all subscribed WebSocket sessions.
#[derive(Debug)]
pub struct TickBatch {
    pub start_change_seq: u64,
    pub end_change_seq: u64,
    pub overflow: bool,
    pub upserts: Vec<TickUpsert>,
    pub removals: Vec<TickRemoval>,
    has_global: bool,
    non_global_bounds: Option<Bounds>,
    full_template: OnceLock<Arc<SeqFrame>>,
    subset_cache: RwLock<SubsetCache>,
}

impl TickBatch {
    /// Marker batch emitted when raw world changes since the previous tick exceeded `capacity`.
    pub fn resync(start_change_seq: u64, end_change_seq: u64) -> Self {
        Self {
            start_change_seq,
            end_change_seq,
            overflow: true,
            upserts: Vec::new(),
            removals: Vec::new(),
            has_global: false,
            non_global_bounds: None,
            full_template: OnceLock::new(),
            subset_cache: RwLock::new(SubsetCache::default()),
        }
    }

    /// Builds a sorted, bounded [`TickBatch`] from coalesced world changes.
    pub fn from_changes(
        start_change_seq: u64,
        end_change_seq: u64,
        mut upserts: Vec<TickUpsert>,
        mut removals: Vec<TickRemoval>,
    ) -> Self {
        upserts.sort_by_key(|u| u.id);
        removals.sort_by_key(|r| r.id);
        let has_global = upserts.iter().any(|u| u.global);
        let non_global_bounds = Bounds::of(&upserts);
        Self {
            start_change_seq,
            end_change_seq,
            overflow: false,
            upserts,
            removals,
            has_global,
            non_global_bounds,
            full_template: OnceLock::new(),
            subset_cache: RwLock::new(SubsetCache::default()),
        }
    }

    #[inline]
    pub fn is_global_entity(entity: &Entity) -> bool {
        matches!(entity.payload, Some(Payload::Weather(_)))
    }

    fn full_template(&self) -> &Arc<SeqFrame> {
        self.full_template.get_or_init(|| {
            let upsert_refs: Vec<&Entity> = self.upserts.iter().map(|u| &*u.entity).collect();
            let removal_ids: Vec<u64> = self.removals.iter().map(|r| r.id).collect();
            Arc::new(SeqFrame::delta(1, Some(&upsert_refs), Some(&removal_ids)))
        })
    }

    #[cfg(test)]
    pub(crate) fn subset_cache_stats(&self) -> (usize, usize) {
        let cache = self.subset_cache.read().unwrap_or_else(|e| e.into_inner());
        (cache.entries.len(), cache.bytes)
    }

    #[inline]
    fn matches_full_removals(&self, removal_ids: &[u64]) -> bool {
        removal_ids.len() == self.removals.len()
            && removal_ids
                .iter()
                .zip(&self.removals)
                .all(|(&id, r)| id == r.id)
    }

    /// Filters this tick batch against `(area, known)` (ignoring changes `<= snap_seq`), lazily
    /// updating `known` via copy-on-write and returning a shared [`SeqFrame`] ready for 8-byte
    /// `seq` patching, or `None` when nothing changed for this session.
    pub fn delta_for(
        &self,
        area: &Area,
        known: &mut Arc<HashSet<u64>>,
        snap_seq: u64,
    ) -> Option<Arc<SeqFrame>> {
        if self.overflow || self.end_change_seq <= snap_seq {
            return None;
        }
        if self.upserts.is_empty() && self.removals.is_empty() {
            return None;
        }

        // Fast-reject: no global upserts, and all non-global upserts are strictly disjoint from
        // `area` (or there are no upserts at all).
        let upserts_disjoint = !self.has_global
            && self
                .non_global_bounds
                .as_ref()
                .is_none_or(|b| b.disjoint_from(area));
        if upserts_disjoint && known.is_empty() {
            return None;
        }

        // Fast path: all changes are strictly newer than `snap_seq`, every upsert enters/stays in
        // `area`, and every removal was actually known by this session.
        if self.start_change_seq > snap_seq
            && self
                .non_global_bounds
                .as_ref()
                .is_none_or(|b| b.contained_in(area))
            && (self.removals.is_empty() || self.removals.iter().all(|r| known.contains(&r.id)))
        {
            if self.upserts.iter().any(|u| !known.contains(&u.id)) || !self.removals.is_empty() {
                let k = Arc::make_mut(known);
                for u in &self.upserts {
                    k.insert(u.id);
                }
                for r in &self.removals {
                    k.remove(&r.id);
                }
            }
            return Some(self.full_template().clone());
        }

        let partial = self.start_change_seq <= snap_seq;

        // Zero-allocation fast subset path when upserts fit in a 64-bit mask.
        if self.upserts.len() <= 64 {
            let mut upsert_mask: u64 = 0;
            let mut removal_ids = Vec::new();
            for (idx, u) in self.upserts.iter().enumerate() {
                if partial && u.change_seq <= snap_seq {
                    continue;
                }
                if !upserts_disjoint && (u.global || area.contains(&u.entity)) {
                    if !known.contains(&u.id) {
                        Arc::make_mut(known).insert(u.id);
                    }
                    upsert_mask |= 1u64 << idx;
                } else if known.contains(&u.id) {
                    Arc::make_mut(known).remove(&u.id);
                    removal_ids.push(u.id);
                }
            }
            for r in &self.removals {
                if partial && r.change_seq <= snap_seq {
                    continue;
                }
                if known.contains(&r.id) {
                    Arc::make_mut(known).remove(&r.id);
                    removal_ids.push(r.id);
                }
            }
            if upsert_mask == 0 && removal_ids.is_empty() {
                return None;
            }
            if removal_ids.len() > 1 && !removal_ids.is_sorted() {
                removal_ids.sort_unstable();
            }

            let all_upserts_mask = if self.upserts.len() == 64 {
                u64::MAX
            } else {
                (1u64 << self.upserts.len()) - 1
            };
            if upsert_mask == all_upserts_mask && self.matches_full_removals(&removal_ids) {
                return Some(self.full_template().clone());
            }

            let key = if removal_ids.is_empty() {
                DeltaCacheKey::MaskNoRemovals(upsert_mask)
            } else {
                DeltaCacheKey::MaskWithRemovals {
                    mask: upsert_mask,
                    removals: removal_ids,
                }
            };

            if let Some(hit) = self
                .subset_cache
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(&key)
            {
                return Some(hit);
            }

            let mut upsert_refs = Vec::with_capacity(upsert_mask.count_ones() as usize);
            let mut m = upsert_mask;
            while m != 0 {
                let i = m.trailing_zeros() as usize;
                m &= m - 1;
                upsert_refs.push(&*self.upserts[i].entity);
            }
            let frame = Arc::new(SeqFrame::delta(
                1,
                Some(&upsert_refs),
                Some(key.removals_slice()),
            ));
            let mut cache = self.subset_cache.write().unwrap_or_else(|e| e.into_inner());
            return Some(cache.insert_if_room(key, frame));
        }

        // General path (> 64 upserts in one tick).
        let mut upsert_indices = Vec::new();
        let mut removal_ids = Vec::new();
        for (idx, u) in self.upserts.iter().enumerate() {
            if partial && u.change_seq <= snap_seq {
                continue;
            }
            if !upserts_disjoint && (u.global || area.contains(&u.entity)) {
                if !known.contains(&u.id) {
                    Arc::make_mut(known).insert(u.id);
                }
                upsert_indices.push(idx);
            } else if known.contains(&u.id) {
                Arc::make_mut(known).remove(&u.id);
                removal_ids.push(u.id);
            }
        }
        for r in &self.removals {
            if partial && r.change_seq <= snap_seq {
                continue;
            }
            if known.contains(&r.id) {
                Arc::make_mut(known).remove(&r.id);
                removal_ids.push(r.id);
            }
        }
        if upsert_indices.is_empty() && removal_ids.is_empty() {
            return None;
        }
        if removal_ids.len() > 1 && !removal_ids.is_sorted() {
            removal_ids.sort_unstable();
        }
        if upsert_indices.len() == self.upserts.len() && self.matches_full_removals(&removal_ids) {
            return Some(self.full_template().clone());
        }
        let upsert_ids: Vec<u64> = upsert_indices
            .iter()
            .map(|&idx| self.upserts[idx].id)
            .collect();
        let key = DeltaCacheKey::Lists {
            upserts: upsert_ids,
            removals: removal_ids,
        };
        if let Some(hit) = self
            .subset_cache
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
        {
            return Some(hit);
        }
        let upsert_refs: Vec<&Entity> = upsert_indices
            .iter()
            .map(|&idx| &*self.upserts[idx].entity)
            .collect();
        let frame = Arc::new(SeqFrame::delta(
            1,
            Some(&upsert_refs),
            Some(key.removals_slice()),
        ));
        let mut cache = self.subset_cache.write().unwrap_or_else(|e| e.into_inner());
        Some(cache.insert_if_room(key, frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::tests::entity;
    use itaverso_proto::{
        decode_server,
        live::{Rect, ServerBody, Subscribe},
    };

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

    #[test]
    fn tick_batch_shares_template_and_filters_sub_ranges_with_seq_patch() {
        let e1 = Arc::new(entity(1, 100.0, 100.0));
        let e2 = Arc::new(entity(2, 50_000.0, 50_000.0)); // outside area()
        let batch = TickBatch::from_changes(
            5,
            6,
            vec![
                TickUpsert {
                    id: 2,
                    change_seq: 6,
                    entity: e2,
                    global: false,
                },
                TickUpsert {
                    id: 1,
                    change_seq: 5,
                    entity: e1,
                    global: false,
                },
            ],
            vec![],
        );

        let a = area();
        let mut k1 = Arc::new(HashSet::new());
        let mut k2 = Arc::new(HashSet::new());
        // Two sessions with the same subset share the exact same Arc<SeqFrame>.
        let f1 = batch.delta_for(&a, &mut k1, 4).unwrap();
        let f2 = batch.delta_for(&a, &mut k2, 4).unwrap();
        assert!(Arc::ptr_eq(&f1, &f2));
        assert_eq!(*k1, HashSet::from([1]));
        assert_eq!(*k2, HashSet::from([1]));

        let msg1 = decode_server(&f1.with_seq(10)).unwrap();
        let msg2 = decode_server(&f2.with_seq(77)).unwrap();
        let Some(ServerBody::Delta(d1)) = msg1.body else {
            panic!("expected Delta");
        };
        let Some(ServerBody::Delta(d2)) = msg2.body else {
            panic!("expected Delta");
        };
        assert_eq!(d1.seq, 10);
        assert_eq!(d2.seq, 77);
        assert_eq!(d1.upserts.as_ref().unwrap().len(), 1);
        assert_eq!(d1.upserts.as_ref().unwrap()[0].id, 1);

        // Partial overlap: snap_seq=5 skips e1 (change_seq=5), and e2 is outside area -> None.
        let mut k3 = Arc::new(HashSet::new());
        assert!(batch.delta_for(&a, &mut k3, 5).is_none());
    }

    #[test]
    fn bounds_disjoint_from_and_cow_known_preservation() {
        let upserts = vec![
            TickUpsert {
                id: 1,
                change_seq: 1,
                entity: Arc::new(entity(1, 100.0, 100.0)),
                global: false,
            },
            TickUpsert {
                id: 2,
                change_seq: 2,
                entity: Arc::new(entity(2, 200.0, 200.0)),
                global: false,
            },
        ];
        let batch = TickBatch::from_changes(1, 2, upserts, vec![]);

        let far = Area {
            rect: Rect {
                min_x: 1000.0,
                min_y: 1000.0,
                max_x: 2000.0,
                max_y: 2000.0,
            },
        };
        assert!(batch.non_global_bounds.unwrap().disjoint_from(&far));
        // Exclusive max boundary: entity at x=200 is disjoint from [0, 200).
        let touch_max = Area {
            rect: Rect {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 100.0,
                max_y: 100.0,
            },
        };
        assert!(batch.non_global_bounds.unwrap().disjoint_from(&touch_max));

        let mut empty_known = Arc::new(HashSet::new());
        let shared = empty_known.clone();
        assert!(batch.delta_for(&far, &mut empty_known, 0).is_none());
        assert!(Arc::ptr_eq(&empty_known, &shared), "CoW preserved on no-op");

        // When entities are already in `known`, updating them inside `area` does not clone `known`.
        let inside = Area {
            rect: Rect {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 500.0,
                max_y: 500.0,
            },
        };
        let mut already_known = Arc::new(HashSet::from([1u64, 2u64]));
        let shared_known = already_known.clone();
        let f = batch.delta_for(&inside, &mut already_known, 0).unwrap();
        assert!(Arc::ptr_eq(&already_known, &shared_known));
        assert!(Arc::ptr_eq(&f, batch.full_template()));
    }

    #[test]
    fn subset_cache_enforces_entry_cap_and_byte_budget() {
        // 1. Entry cap (MAX_SUBSET_CACHE_ENTRIES = 64) via > 64 distinct single-entity subsets.
        let upserts: Vec<TickUpsert> = (0..100u64)
            .map(|i| TickUpsert {
                id: i + 1,
                change_seq: i + 1,
                entity: Arc::new(entity(i + 1, (i as f32) * 1000.0, 0.0)),
                global: false,
            })
            .collect();
        let batch = TickBatch::from_changes(1, 100, upserts, vec![]);
        for i in 0..100u64 {
            let x = (i as f32) * 1000.0;
            let a = Area {
                rect: Rect {
                    min_x: x - 10.0,
                    min_y: -10.0,
                    max_x: x + 10.0,
                    max_y: 10.0,
                },
            };
            let mut k = Arc::new(HashSet::new());
            let frame = batch.delta_for(&a, &mut k, 0).unwrap();
            let decoded = decode_server(&frame.with_seq(1)).unwrap();
            let Some(ServerBody::Delta(d)) = decoded.body else {
                panic!("expected Delta");
            };
            assert_eq!(d.upserts.unwrap()[0].id, i + 1);
        }
        let (entries, bytes) = batch.subset_cache_stats();
        assert_eq!(entries, MAX_SUBSET_CACHE_ENTRIES);
        assert!(bytes <= MAX_SUBSET_CACHE_BYTES);

        // 2. Byte budget (MAX_SUBSET_CACHE_BYTES = 256 KiB): large Weather entities exceed 256 KiB
        //    well before 64 entries.
        let big_upserts: Vec<TickUpsert> = (0..64u64)
            .map(|i| {
                let mut e = entity(i + 1, (i as f32) * 1000.0, 0.0);
                e.payload = Some(Payload::Aircraft(Box::new(
                    itaverso_proto::live::Aircraft {
                        icao24: i as u32,
                        callsign: Some("X".repeat(20_000)),
                        type_code: Some("A320".into()),
                        on_ground: false,
                    },
                )));
                TickUpsert {
                    id: i + 1,
                    change_seq: i + 1,
                    entity: Arc::new(e),
                    global: false,
                }
            })
            .collect();
        let big_batch = TickBatch::from_changes(1, 64, big_upserts, vec![]);
        for i in 0..30u64 {
            let x = (i as f32) * 1000.0;
            let a = Area {
                rect: Rect {
                    min_x: x - 10.0,
                    min_y: -10.0,
                    max_x: x + 10.0,
                    max_y: 10.0,
                },
            };
            let mut k = Arc::new(HashSet::new());
            let frame = big_batch.delta_for(&a, &mut k, 0).unwrap();
            assert!(!frame.as_bytes().is_empty());
        }
        let (entries, bytes) = big_batch.subset_cache_stats();
        assert!(entries < MAX_SUBSET_CACHE_ENTRIES, "entries={entries}");
        assert!(
            bytes <= MAX_SUBSET_CACHE_BYTES,
            "bytes={bytes} exceeded {MAX_SUBSET_CACHE_BYTES}"
        );
    }
}
