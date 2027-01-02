//! In-memory world state: the latest version of every live entity, plus centralized 5 Hz tick
//! coalescing.
//!
//! Writers (the ingestors, the demo feed) call [`World::upsert`] / [`World::remove`], which
//! update the entity map and stage the latest change per id into the current tick window without
//! waking sessions per entity. Once per tick, [`World::flush_tick`] builds a single shared
//! [`TickBatch`] and broadcasts it to subscribed sessions; sessions that take a snapshot read
//! `entities`, `change_seq`, and [`broadcast::Sender::subscribe`] under the same read lock so
//! nothing is missed or duplicated.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
};

use itaverso_proto::{Kind, SeqFrame, live::Entity};
use tokio::sync::broadcast;

use crate::{
    coalesce::{TickBatch, TickRemoval, TickUpsert},
    viewport::Area,
};

/// Maximum number of coalesced tick batches retained in the broadcast ring (~12.8 s at 5 Hz).
pub const DEFAULT_BROADCAST_CAPACITY: usize = 64;

const MAX_SNAPSHOT_CACHE_ENTRIES: usize = 16;

/// One change: the entity's new state, or `None` when it left the world.
#[derive(Clone, Debug)]
pub struct Change {
    pub id: u64,
    pub entity: Option<Arc<Entity>>,
}

/// Consistent snapshot of an [`Area`], with a shared serialized template and a subscription for
/// subsequent coalesced tick batches.
pub struct WorldSnapshot {
    pub frame: Arc<SeqFrame>,
    pub known: Arc<HashSet<u64>>,
    pub snap_seq: u64,
    pub rx: broadcast::Receiver<Arc<TickBatch>>,
}

type AreaBits = [u32; 4];

fn area_bits(area: &Area) -> AreaBits {
    [
        area.rect.min_x.to_bits(),
        area.rect.min_y.to_bits(),
        area.rect.max_x.to_bits(),
        area.rect.max_y.to_bits(),
    ]
}

#[derive(Default)]
struct SnapshotCache {
    change_seq: u64,
    entries: VecDeque<(AreaBits, Arc<SeqFrame>, Arc<HashSet<u64>>)>,
}

impl SnapshotCache {
    fn get_lru(
        &mut self,
        snap_seq: u64,
        bits: AreaBits,
    ) -> Option<(Arc<SeqFrame>, Arc<HashSet<u64>>)> {
        if self.change_seq != snap_seq {
            return None;
        }
        let idx = self.entries.iter().position(|(b, _, _)| *b == bits)?;
        let entry = if idx + 1 < self.entries.len() {
            let item = self.entries.remove(idx)?;
            let out = (item.1.clone(), item.2.clone());
            self.entries.push_back(item);
            out
        } else {
            let item = &self.entries[idx];
            (item.1.clone(), item.2.clone())
        };
        Some(entry)
    }

    fn insert_lru(
        &mut self,
        snap_seq: u64,
        bits: AreaBits,
        frame: Arc<SeqFrame>,
        known: Arc<HashSet<u64>>,
    ) {
        if self.change_seq < snap_seq {
            self.entries.clear();
            self.change_seq = snap_seq;
        }
        if self.change_seq != snap_seq {
            return;
        }
        if let Some(idx) = self.entries.iter().position(|(b, _, _)| *b == bits) {
            if idx + 1 < self.entries.len()
                && let Some(item) = self.entries.remove(idx)
            {
                self.entries.push_back(item);
            }
            return;
        }
        if self.entries.len() >= MAX_SNAPSHOT_CACHE_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back((bits, frame, known));
    }
}

struct WorldState {
    entities: HashMap<u64, Arc<Entity>>,
    change_seq: u64,
    pending_start_seq: Option<u64>,
    pending_end_seq: u64,
    pending_changes: HashMap<u64, (Option<Arc<Entity>>, u64)>,
    pending_raw_changes: usize,
    pending_overflow: bool,
}

impl WorldState {
    fn new() -> Self {
        Self {
            entities: HashMap::new(),
            change_seq: 0,
            pending_start_seq: None,
            pending_end_seq: 0,
            pending_changes: HashMap::new(),
            pending_raw_changes: 0,
            pending_overflow: false,
        }
    }

    fn record_change(&mut self, id: u64, entity: Option<Arc<Entity>>, capacity: usize) {
        self.change_seq += 1;
        let seq = self.change_seq;
        self.stage_change(id, entity, seq, capacity);
    }

    fn stage_change(&mut self, id: u64, entity: Option<Arc<Entity>>, seq: u64, capacity: usize) {
        if self.pending_start_seq.is_none() {
            self.pending_start_seq = Some(seq);
        }
        self.pending_end_seq = seq;
        self.pending_raw_changes += 1;
        if !self.pending_overflow {
            if self.pending_raw_changes > capacity {
                self.pending_overflow = true;
                self.pending_changes.clear();
            } else {
                self.pending_changes.insert(id, (entity, seq));
            }
        }
    }
}

fn kind_slot(entity: &Entity) -> Option<usize> {
    match entity.payload.as_ref().map(Kind::of_payload) {
        Some(Kind::Vessel) => Some(0),
        Some(Kind::Aircraft) => Some(1),
        Some(Kind::Weather) => Some(2),
        _ => None,
    }
}

pub struct World {
    state: RwLock<WorldState>,
    snapshot_cache: Mutex<SnapshotCache>,
    flush_mu: Mutex<()>,
    tx: broadcast::Sender<Arc<TickBatch>>,
    change_seq: AtomicU64,
    dirty: AtomicBool,
    kind_counts: [AtomicUsize; 3],
    max_raw_changes: usize,
    broadcast_capacity: usize,
}

impl World {
    /// `capacity` is the maximum raw world changes per tick before a resync is triggered; the
    /// broadcast ring capacity is bounded to `capacity.clamp(1, DEFAULT_BROADCAST_CAPACITY)`.
    pub fn new(capacity: usize) -> Self {
        Self::with_capacities(capacity, capacity.clamp(1, DEFAULT_BROADCAST_CAPACITY))
    }

    /// Creates a world with explicit per-tick raw-change cap and broadcast ring capacity.
    pub fn with_capacities(max_raw_changes: usize, broadcast_capacity: usize) -> Self {
        let broadcast_capacity = broadcast_capacity.max(1);
        let (tx, _) = broadcast::channel(broadcast_capacity);
        Self {
            state: RwLock::new(WorldState::new()),
            snapshot_cache: Mutex::new(SnapshotCache::default()),
            flush_mu: Mutex::new(()),
            tx,
            change_seq: AtomicU64::new(0),
            dirty: AtomicBool::new(false),
            kind_counts: [
                AtomicUsize::new(0),
                AtomicUsize::new(0),
                AtomicUsize::new(0),
            ],
            max_raw_changes,
            broadcast_capacity,
        }
    }

    /// Configured broadcast ring capacity in tick batches.
    pub fn broadcast_capacity(&self) -> usize {
        self.broadcast_capacity
    }

    #[inline]
    fn adjust_counts_insert(&self, old: Option<&Entity>, new: &Entity) {
        let old_slot = old.and_then(kind_slot);
        let new_slot = kind_slot(new);
        if old_slot != new_slot {
            if let Some(s) = old_slot {
                self.kind_counts[s].fetch_sub(1, Ordering::Relaxed);
            }
            if let Some(s) = new_slot {
                self.kind_counts[s].fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    #[inline]
    fn adjust_counts_remove(&self, old: &Entity) {
        if let Some(s) = kind_slot(old) {
            self.kind_counts[s].fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// Inserts or replaces an entity (by `entity.id`).
    pub fn upsert(&self, entity: Entity) {
        let id = entity.id;
        let entity = Arc::new(entity);
        let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
        let old = st.entities.insert(id, entity.clone());
        self.adjust_counts_insert(old.as_deref(), &entity);
        st.record_change(id, Some(entity), self.max_raw_changes);
        self.change_seq.store(st.change_seq, Ordering::Release);
        self.dirty.store(true, Ordering::Release);
    }

    /// Removes an entity; a no-op if it is not there.
    pub fn remove(&self, id: u64) {
        let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = st.entities.remove(&id) {
            self.adjust_counts_remove(&old);
            st.record_change(id, None, self.max_raw_changes);
            self.change_seq.store(st.change_seq, Ordering::Release);
            self.dirty.store(true, Ordering::Release);
        }
    }

    /// Applies a batch of removals and upserts under a single write lock and a single `change_seq`
    /// bump (returns the number of effective mutations applied).
    pub fn apply_batch(&self, upserts: Vec<Entity>, removals: Vec<u64>) -> usize {
        if upserts.is_empty() && removals.is_empty() {
            return 0;
        }
        let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
        let next_seq = st.change_seq + 1;
        let mut applied = 0usize;
        for id in removals {
            if let Some(old) = st.entities.remove(&id) {
                self.adjust_counts_remove(&old);
                st.stage_change(id, None, next_seq, self.max_raw_changes);
                applied += 1;
            }
        }
        for entity in upserts {
            let id = entity.id;
            let entity = Arc::new(entity);
            let old = st.entities.insert(id, entity.clone());
            self.adjust_counts_insert(old.as_deref(), &entity);
            st.stage_change(id, Some(entity), next_seq, self.max_raw_changes);
            applied += 1;
        }
        if applied > 0 {
            st.change_seq = next_seq;
            self.change_seq.store(next_seq, Ordering::Release);
            self.dirty.store(true, Ordering::Release);
        }
        applied
    }

    /// Everything inside `area` (sorted by id), and a receiver for every coalesced tick after it.
    pub fn snapshot(&self, area: &Area) -> (Vec<Arc<Entity>>, broadcast::Receiver<Arc<TickBatch>>) {
        let (mut out, rx) = {
            let st = self.state.read().unwrap_or_else(|e| e.into_inner());
            let rx = self.tx.subscribe();
            let out: Vec<_> = st
                .entities
                .values()
                .filter(|e| area.contains(e))
                .cloned()
                .collect();
            (out, rx)
        };
        out.sort_by_key(|e| e.id);
        (out, rx)
    }

    /// Subscribes to `area` using a per-`change_seq` shared serialized `Snapshot` LRU cache so
    /// concurrent clients watching the same viewport avoid redundant serialization and cloning.
    pub fn subscribe_snapshot(&self, area: &Area) -> WorldSnapshot {
        let bits = area_bits(area);

        // Lock-decoupled fast path: subscribe before reading `change_seq` so no subsequent
        // `TickBatch` can be missed, then probe `snapshot_cache` without holding `state.read()`.
        {
            let rx = self.tx.subscribe();
            let snap_seq = self.change_seq.load(Ordering::Acquire);
            let hit = self
                .snapshot_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_lru(snap_seq, bits);
            if let Some((frame, known)) = hit {
                return WorldSnapshot {
                    frame,
                    known,
                    snap_seq,
                    rx,
                };
            }
        }

        // Cache miss: copy matching Arc<Entity> references under `state.read()`, release the lock,
        // then sort, serialize, and populate the LRU cache.
        let (mut entities, rx, snap_seq) = {
            let st = self.state.read().unwrap_or_else(|e| e.into_inner());
            let snap_seq = st.change_seq;
            let rx = self.tx.subscribe();
            let out: Vec<_> = st
                .entities
                .values()
                .filter(|e| area.contains(e))
                .cloned()
                .collect();
            (out, rx, snap_seq)
        };

        entities.sort_by_key(|e| e.id);
        let refs: Vec<&Entity> = entities.iter().map(|e| &**e).collect();
        let frame = Arc::new(SeqFrame::snapshot(1, Some(area.rect), Some(&refs)));
        let known: Arc<HashSet<u64>> = Arc::new(entities.iter().map(|e| e.id).collect());

        self.snapshot_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert_lru(snap_seq, bits, frame.clone(), known.clone());

        WorldSnapshot {
            frame,
            known,
            snap_seq,
            rx,
        }
    }

    /// Flushes all pending world changes since the last tick into one shared [`TickBatch`] and
    /// broadcasts it to subscribed sessions. Does nothing when no changes are pending.
    pub fn flush_tick(&self) -> Option<Arc<TickBatch>> {
        if !self.dirty.load(Ordering::Acquire) {
            return None;
        }
        let _guard = self.flush_mu.lock().unwrap_or_else(|e| e.into_inner());
        enum Drained {
            Empty,
            Resync {
                start: u64,
                end: u64,
            },
            Changes {
                start: u64,
                end: u64,
                upserts: Vec<TickUpsert>,
                removals: Vec<TickRemoval>,
            },
        }

        let drained = {
            let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
            self.dirty.store(false, Ordering::Release);
            if st.pending_raw_changes == 0 {
                Drained::Empty
            } else {
                let start = st.pending_start_seq.take().unwrap_or(st.change_seq);
                let end = st.pending_end_seq;
                let overflow = st.pending_overflow;
                st.pending_raw_changes = 0;
                st.pending_overflow = false;
                if self.tx.receiver_count() == 0 {
                    st.pending_changes.clear();
                    Drained::Empty
                } else if overflow {
                    st.pending_changes.clear();
                    Drained::Resync { start, end }
                } else {
                    let mut upserts = Vec::with_capacity(st.pending_changes.len());
                    let mut removals = Vec::new();
                    for (id, (entity, change_seq)) in st.pending_changes.drain() {
                        match entity {
                            Some(entity) => {
                                let global = TickBatch::is_global_entity(&entity);
                                upserts.push(TickUpsert {
                                    id,
                                    change_seq,
                                    entity,
                                    global,
                                });
                            }
                            None => removals.push(TickRemoval { id, change_seq }),
                        }
                    }
                    Drained::Changes {
                        start,
                        end,
                        upserts,
                        removals,
                    }
                }
            }
        };

        let batch = match drained {
            Drained::Empty => return None,
            Drained::Resync { start, end } => Arc::new(TickBatch::resync(start, end)),
            Drained::Changes {
                start,
                end,
                upserts,
                removals,
            } => Arc::new(TickBatch::from_changes(start, end, upserts, removals)),
        };

        let _ = self.tx.send(batch.clone());
        Some(batch)
    }

    /// Entity counts per kind, lock-free O(1) for `/metrics`.
    pub fn counts(&self) -> [(Kind, usize); 3] {
        [
            (Kind::Vessel, self.kind_counts[0].load(Ordering::Relaxed)),
            (Kind::Aircraft, self.kind_counts[1].load(Ordering::Relaxed)),
            (Kind::Weather, self.kind_counts[2].load(Ordering::Relaxed)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_proto::{
        decode_server,
        live::{Aircraft, Payload, Rect, ServerBody, Subscribe, Vec2},
    };

    fn plane(id: u64, x: f32, y: f32) -> Entity {
        Entity {
            id,
            pos: Some(Vec2 { x, y }),
            heading_deg: Some(90.0),
            speed_ms: Some(150.0),
            altitude_m: Some(5000.0),
            updated_ms: 1_700_000_000_000,
            payload: Some(Payload::Aircraft(Box::new(Aircraft {
                icao24: id as u32,
                callsign: Some(format!("TST{id}")),
                type_code: Some("A320".into()),
                on_ground: false,
            }))),
        }
    }

    fn area(min: f32, max: f32) -> Area {
        Area::from_subscribe(
            &Subscribe {
                viewport: Some(Rect {
                    min_x: min,
                    min_y: min,
                    max_x: max,
                    max_y: max,
                }),
                zoom: 7.0,
            },
            1e6,
        )
        .unwrap()
    }

    #[test]
    fn idle_flush_is_noop_and_high_fanout_shares_templates() {
        let world = World::new(256);
        let a_in = area(0.0, 1000.0);
        let a_far = area(40_000.0, 41_000.0);

        // No subscribers / no changes -> flush_tick is a no-op.
        assert!(world.flush_tick().is_none());

        world.upsert(plane(1, 500.0, 500.0));
        // Still no subscribers -> flush_tick clears pending without building a batch.
        assert!(world.flush_tick().is_none());

        // Two subscribers on identical viewport share the exact Snapshot SeqFrame Arc.
        let s1 = world.subscribe_snapshot(&a_in);
        let s2 = world.subscribe_snapshot(&a_in);
        assert!(Arc::ptr_eq(&s1.frame, &s2.frame));

        // Idle tick after subscribe -> no broadcast emitted.
        assert!(world.flush_tick().is_none());

        // Global weather + in-area plane + out-of-area plane in one tick.
        world.upsert(plane(2, 600.0, 600.0));
        world.upsert(plane(3, 50_000.0, 50_000.0));
        world.upsert(Entity {
            id: 99,
            pos: Some(Vec2 { x: 0.0, y: 0.0 }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1_700_000_000_000,
            payload: Some(Payload::Weather(Box::default())),
        });

        let batch = world.flush_tick().expect("batch emitted");
        assert!(!batch.overflow);
        // Idle right after flush -> no batch.
        assert!(world.flush_tick().is_none());

        // 250 sessions on `a_in` share the exact same Arc<SeqFrame> subset template.
        let mut first_frame = None;
        for seq in 1..=250u64 {
            let mut known = s1.known.clone();
            let frame = batch.delta_for(&a_in, &mut known, s1.snap_seq).unwrap();
            if let Some(prev) = &first_frame {
                assert!(Arc::ptr_eq(prev, &frame));
            } else {
                first_frame = Some(frame.clone());
            }
            let bytes = frame.with_seq(seq + 10);
            let Some(ServerBody::Delta(d)) = decode_server(&bytes).unwrap().body else {
                panic!("expected Delta");
            };
            assert_eq!(d.seq, seq + 10);
            assert_eq!(
                d.upserts.unwrap().iter().map(|e| e.id).collect::<Vec<_>>(),
                vec![2, 99]
            );
        }

        // Far viewport sees only global Weather.
        let mut far_known = Arc::new(HashSet::new());
        let far_frame = batch
            .delta_for(&a_far, &mut far_known, s1.snap_seq)
            .unwrap();
        let Some(ServerBody::Delta(df)) = decode_server(&far_frame.with_seq(2)).unwrap().body
        else {
            panic!("expected Delta");
        };
        assert_eq!(
            df.upserts.unwrap().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![99]
        );
    }

    #[test]
    fn broadcast_capacity_is_bounded_independently_of_raw_change_cap() {
        let world = World::new(4096);
        assert_eq!(world.broadcast_capacity(), DEFAULT_BROADCAST_CAPACITY);
        let a = area(0.0, 1000.0);
        let mut snap = world.subscribe_snapshot(&a);
        // Push more ticks than DEFAULT_BROADCAST_CAPACITY without reading: oldest ticks are
        // evicted instead of retaining 4096 TickBatches.
        for i in 1..=(DEFAULT_BROADCAST_CAPACITY as u64 + 10) {
            world.upsert(plane(1, i as f32, 10.0));
            world.flush_tick().expect("batch");
        }
        assert!(matches!(
            snap.rx.try_recv(),
            Err(broadcast::error::TryRecvError::Lagged(10))
        ));
    }

    #[test]
    fn snapshot_cache_evicts_lru_instead_of_freezing() {
        let world = World::new(256);
        world.upsert(plane(1, 50.0, 50.0));
        // Fill all 16 slots with distinct areas 0..16.
        let areas: Vec<Area> = (0..(MAX_SNAPSHOT_CACHE_ENTRIES + 4))
            .map(|i| area(i as f32 * 10.0, i as f32 * 10.0 + 1000.0))
            .collect();
        let first_snap = world.subscribe_snapshot(&areas[0]);
        for a in &areas[1..MAX_SNAPSHOT_CACHE_ENTRIES] {
            let _ = world.subscribe_snapshot(a);
        }
        // Touch area[0] so it becomes MRU; area[1] is now LRU.
        let touched = world.subscribe_snapshot(&areas[0]);
        assert!(Arc::ptr_eq(&first_snap.frame, &touched.frame));

        // Insert a 17th area: evicts area[1], caches area[16] cleanly instead of freezing.
        let s16_a = world.subscribe_snapshot(&areas[MAX_SNAPSHOT_CACHE_ENTRIES]);
        let s16_b = world.subscribe_snapshot(&areas[MAX_SNAPSHOT_CACHE_ENTRIES]);
        assert!(
            Arc::ptr_eq(&s16_a.frame, &s16_b.frame),
            "new viewport must be cached after LRU eviction"
        );
        // area[0] was MRU so it stayed cached.
        let still_hot = world.subscribe_snapshot(&areas[0]);
        assert!(Arc::ptr_eq(&first_snap.frame, &still_hot.frame));
    }

    #[test]
    fn apply_batch_updates_atomically_and_maintains_lock_free_counts() {
        use itaverso_proto::live::Vessel;

        let world = World::new(256);
        let a = area(-1000.0, 1000.0);
        let s0 = world.subscribe_snapshot(&a);
        assert_eq!(s0.snap_seq, 0);
        assert_eq!(
            world.counts(),
            [(Kind::Vessel, 0), (Kind::Aircraft, 0), (Kind::Weather, 0)]
        );

        let vessel = Entity {
            id: 10,
            pos: Some(Vec2 { x: 10.0, y: 10.0 }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1,
            payload: Some(Payload::Vessel(Box::new(Vessel {
                mmsi: 10,
                name: None,
                ship_type: 70,
                nav_status: 0,
            }))),
        };
        let weather = Entity {
            id: 20,
            pos: Some(Vec2 { x: 0.0, y: 0.0 }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1,
            payload: Some(Payload::Weather(Box::default())),
        };
        let applied = world.apply_batch(
            vec![plane(1, 5.0, 5.0), plane(2, 6.0, 6.0), vessel, weather],
            vec![999],
        );
        assert_eq!(applied, 4);
        assert_eq!(
            world.counts(),
            [(Kind::Vessel, 1), (Kind::Aircraft, 2), (Kind::Weather, 1)]
        );

        // Single change_seq bump for the whole batch.
        let s1 = world.subscribe_snapshot(&a);
        assert_eq!(s1.snap_seq, 1);

        // Remove 1 aircraft + replace 1 aircraft + insert 1 new aircraft in one batch.
        let applied2 = world.apply_batch(vec![plane(2, 7.0, 7.0), plane(3, 8.0, 8.0)], vec![1, 10]);
        assert_eq!(applied2, 4);
        assert_eq!(
            world.counts(),
            [(Kind::Vessel, 0), (Kind::Aircraft, 2), (Kind::Weather, 1)]
        );
        let s2 = world.subscribe_snapshot(&a);
        assert_eq!(s2.snap_seq, 2);
    }
}
