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
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use itaverso_proto::{Kind, SeqFrame, live::Entity};
use tokio::sync::broadcast;

use crate::{
    coalesce::{TickBatch, TickRemoval, TickUpsert},
    viewport::Area,
};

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
    entries: Vec<(AreaBits, Arc<SeqFrame>, Arc<HashSet<u64>>)>,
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

pub struct World {
    state: RwLock<WorldState>,
    snapshot_cache: Mutex<SnapshotCache>,
    flush_mu: Mutex<()>,
    tx: broadcast::Sender<Arc<TickBatch>>,
    dirty: AtomicBool,
    capacity: usize,
}

impl World {
    /// `capacity` is how many changes a session may fall behind before it is resynced with a
    /// fresh snapshot (see `session.rs`).
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity.max(1));
        Self {
            state: RwLock::new(WorldState::new()),
            snapshot_cache: Mutex::new(SnapshotCache::default()),
            flush_mu: Mutex::new(()),
            tx,
            dirty: AtomicBool::new(false),
            capacity,
        }
    }

    /// Inserts or replaces an entity (by `entity.id`).
    pub fn upsert(&self, entity: Entity) {
        let id = entity.id;
        let entity = Arc::new(entity);
        let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
        st.entities.insert(id, entity.clone());
        st.record_change(id, Some(entity), self.capacity);
        self.dirty.store(true, Ordering::Release);
    }

    /// Removes an entity; a no-op if it is not there.
    pub fn remove(&self, id: u64) {
        let mut st = self.state.write().unwrap_or_else(|e| e.into_inner());
        if st.entities.remove(&id).is_some() {
            st.record_change(id, None, self.capacity);
            self.dirty.store(true, Ordering::Release);
        }
    }

    /// Everything inside `area` (sorted by id), and a receiver for every coalesced tick after it.
    pub fn snapshot(&self, area: &Area) -> (Vec<Arc<Entity>>, broadcast::Receiver<Arc<TickBatch>>) {
        let st = self.state.read().unwrap_or_else(|e| e.into_inner());
        let rx = self.tx.subscribe();
        let mut out: Vec<_> = st
            .entities
            .values()
            .filter(|e| area.contains(e))
            .cloned()
            .collect();
        out.sort_by_key(|e| e.id);
        (out, rx)
    }

    /// Subscribes to `area` using a per-`change_seq` shared serialized `Snapshot` template cache so
    /// concurrent clients watching the same viewport avoid redundant serialization and cloning.
    pub fn subscribe_snapshot(&self, area: &Area) -> WorldSnapshot {
        let bits = area_bits(area);
        let (entities, rx, snap_seq) = {
            let st = self.state.read().unwrap_or_else(|e| e.into_inner());
            let snap_seq = st.change_seq;
            let rx = self.tx.subscribe();
            {
                let cache = self
                    .snapshot_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if cache.change_seq == snap_seq
                    && let Some((_, frame, known)) =
                        cache.entries.iter().find(|(b, _, _)| *b == bits)
                {
                    return WorldSnapshot {
                        frame: frame.clone(),
                        known: known.clone(),
                        snap_seq,
                        rx,
                    };
                }
            }
            let mut out: Vec<_> = st
                .entities
                .values()
                .filter(|e| area.contains(e))
                .cloned()
                .collect();
            out.sort_by_key(|e| e.id);
            (out, rx, snap_seq)
        };

        let refs: Vec<&Entity> = entities.iter().map(|e| &**e).collect();
        let frame = Arc::new(SeqFrame::snapshot(1, Some(area.rect), Some(&refs)));
        let known: Arc<HashSet<u64>> = Arc::new(entities.iter().map(|e| e.id).collect());

        let mut cache = self
            .snapshot_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if cache.change_seq < snap_seq {
            cache.entries.clear();
            cache.change_seq = snap_seq;
        }
        if cache.change_seq == snap_seq
            && !cache.entries.iter().any(|(b, _, _)| *b == bits)
            && cache.entries.len() < MAX_SNAPSHOT_CACHE_ENTRIES
        {
            cache.entries.push((bits, frame.clone(), known.clone()));
        }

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

    /// Entity counts per kind, for `/metrics`.
    pub fn counts(&self) -> [(Kind, usize); 3] {
        let st = self.state.read().unwrap_or_else(|e| e.into_inner());
        let mut counts = [(Kind::Vessel, 0), (Kind::Aircraft, 0), (Kind::Weather, 0)];
        for e in st.entities.values() {
            let kind = e.payload.as_ref().map(Kind::of_payload);
            if let Some(slot) = counts.iter_mut().find(|(k, _)| Some(*k) == kind) {
                slot.1 += 1;
            }
        }
        counts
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
            let mut known = (*s1.known).clone();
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
        let mut far_known = HashSet::new();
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
}
