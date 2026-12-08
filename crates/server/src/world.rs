//! In-memory world state: the latest version of every live entity, plus a broadcast of changes.
//!
//! Writers (the ingestors, the demo feed) call [`World::upsert`] / [`World::remove`]. Each change
//! is published on a bounded broadcast channel *while the write lock is held*, and readers take a
//! snapshot and subscribe under the read lock ([`World::snapshot`]), so a session never misses a
//! change made after its snapshot nor sees one twice.

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use itaverso_proto::{Kind, live::Entity};
use tokio::sync::broadcast;

use crate::viewport::Area;

/// One change: the entity's new state, or `None` when it left the world.
#[derive(Clone, Debug)]
pub struct Change {
    pub id: u64,
    pub entity: Option<Arc<Entity>>,
}

pub struct World {
    entities: RwLock<HashMap<u64, Arc<Entity>>>,
    tx: broadcast::Sender<Change>,
}

impl World {
    /// `capacity` is how many changes a session may fall behind before it is resynced with a
    /// fresh snapshot (see `session.rs`).
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self {
            entities: RwLock::new(HashMap::new()),
            tx,
        }
    }

    /// Inserts or replaces an entity (by `entity.id`).
    pub fn upsert(&self, entity: Entity) {
        let id = entity.id;
        let entity = Arc::new(entity);
        let mut map = self.entities.write().unwrap_or_else(|e| e.into_inner());
        map.insert(id, entity.clone());
        // An error only means nobody is subscribed.
        let _ = self.tx.send(Change {
            id,
            entity: Some(entity),
        });
    }

    /// Removes an entity; a no-op if it is not there.
    pub fn remove(&self, id: u64) {
        let mut map = self.entities.write().unwrap_or_else(|e| e.into_inner());
        if map.remove(&id).is_some() {
            let _ = self.tx.send(Change { id, entity: None });
        }
    }

    /// Everything inside `area` (sorted by id), and a receiver for every change after it.
    pub fn snapshot(&self, area: &Area) -> (Vec<Arc<Entity>>, broadcast::Receiver<Change>) {
        let map = self.entities.read().unwrap_or_else(|e| e.into_inner());
        let rx = self.tx.subscribe();
        let mut out: Vec<_> = map.values().filter(|e| area.contains(e)).cloned().collect();
        out.sort_by_key(|e| e.id);
        (out, rx)
    }

    /// Entity counts per kind, for `/metrics`.
    pub fn counts(&self) -> [(Kind, usize); 5] {
        let map = self.entities.read().unwrap_or_else(|e| e.into_inner());
        let mut counts = [
            (Kind::Vessel, 0),
            (Kind::Aircraft, 0),
            (Kind::Weather, 0),
            (Kind::Car, 0),
            (Kind::Bus, 0),
        ];
        for e in map.values() {
            let kind = e.payload.as_ref().map(Kind::of_payload);
            if let Some(slot) = counts.iter_mut().find(|(k, _)| Some(*k) == kind) {
                slot.1 += 1;
            }
        }
        counts
    }
}
