//! Itaverso live protocol (#50).
//!
//! The wire format is the FlatBuffers schema in [`schema/live.fbs`](../schema/live.fbs). Its Rust
//! bindings are generated at build time by planus (see `build.rs`) into [`live`]; this crate adds
//! a few helpers on top: framing ([`encode_server`], [`decode_client`], …), stable entity ids
//! ([`entity_id`]) and the position convention ([`pos_from_lonlat`]).
//!
//! The crate builds for native and `wasm32-unknown-unknown`, so the server and the viewer share it.

// planus' generated (de)serialisers use `unsafe` for unchecked buffer writes; the workspace denies
// `unsafe_code`, so it is allowed for the generated module only. Hand-written code stays safe.
#[allow(
    unsafe_code,
    clippy::all,
    clippy::pedantic,
    missing_docs,
    unused_imports,
    dead_code,
    non_camel_case_types,
    non_snake_case
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/live.rs"));
}

/// The generated types: owned (`ServerMessage`, `Entity`, …) and zero-copy readers (`…Ref`).
pub use generated::itaverso::live;

use itaverso_shared::grid::{LonLat, lonlat_to_px};
use live::{ClientMessage, ServerMessage, Vec2};
use planus::{Builder, ReadAsRoot};

/// Bumped on a breaking schema change; sent in every [`live::Heartbeat`].
pub const PROTOCOL_VERSION: u16 = 1;

/// Maximum entities or removals accepted in one decoded [`ServerMessage`] (defends against
/// FlatBuffers table-sharing amplification).
pub const MAX_DECODED_ENTITIES: usize = 16_384;

/// Entity families. The top byte of an [`entity_id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Vessel = 1,
    Aircraft = 2,
    Weather = 3,
    /// Retired wire slot kept for FlatBuffers union compatibility.
    Car = 4,
    /// Retired wire slot kept for FlatBuffers union compatibility.
    Bus = 5,
}

impl Kind {
    /// The kind encoded in an id from [`entity_id`], if any.
    pub fn of_id(id: u64) -> Option<Self> {
        match id >> 56 {
            1 => Some(Self::Vessel),
            2 => Some(Self::Aircraft),
            3 => Some(Self::Weather),
            4 => Some(Self::Car),
            5 => Some(Self::Bus),
            _ => None,
        }
    }

    /// The kind of a payload.
    pub fn of_payload(p: &live::Payload) -> Self {
        match p {
            live::Payload::Vessel(_) => Self::Vessel,
            live::Payload::Aircraft(_) => Self::Aircraft,
            live::Payload::Weather(_) => Self::Weather,
            live::Payload::Car(_) => Self::Car,
            live::Payload::Bus(_) => Self::Bus,
        }
    }
}

#[cfg(test)]
mod bus_tests {
    use super::*;
    use live::{Bus, BusKind, Entity, Payload, Vec2};

    #[test]
    fn bus_roundtrip() {
        let id = entity_id(Kind::Bus, 42);
        assert_eq!(Kind::of_id(id), Some(Kind::Bus));
        let e = Entity {
            id,
            pos: Some(Vec2 { x: 100.0, y: -50.0 }),
            heading_deg: Some(90.0),
            speed_ms: Some(5.5),
            altitude_m: None,
            updated_ms: 1_765_000_000_000,
            payload: Some(Payload::Bus(Box::new(Bus {
                line: Some("05".into()),
                name: Some("Gaivota via Pista / Centro".into()),
                headsign: Some("Centro".into()),
                kind: BusKind::Municipal,
                direction: 0,
                delay_s: 15,
                scheduled: true,
            }))),
        };
        let encoded = encode_server(&ServerMessage {
            body: Some(live::ServerBody::Delta(Box::new(live::Delta {
                seq: 1,
                upserts: Some(vec![e]),
                removals: None,
            }))),
        });
        let decoded = decode_server(&encoded).unwrap();
        let Some(live::ServerBody::Delta(d)) = decoded.body else {
            panic!("expected Delta");
        };
        let ent = &d.upserts.unwrap()[0];
        assert_eq!(ent.id, id);
        let Some(Payload::Bus(b)) = &ent.payload else {
            panic!("expected Bus payload");
        };
        assert_eq!(b.line.as_deref(), Some("05"));
        assert_eq!(b.kind, BusKind::Municipal);
        assert!(b.scheduled);
    }
}

/// A stable id unique across kinds: the kind in the top byte, the source's own id (MMSI, ICAO
/// 24-bit address, a weather point number) in the low 56 bits.
pub const fn entity_id(kind: Kind, native: u64) -> u64 {
    ((kind as u64) << 56) | (native & 0x00ff_ffff_ffff_ffff)
}

/// The wire position of a ground point: canvas px of `docs/grid.md`, height ignored (see the
/// schema header for why altitude travels separately).
pub fn pos_from_lonlat(lon: f64, lat: f64) -> Vec2 {
    let (x, y) = lonlat_to_px(LonLat::new(lon, lat, 0.0));
    Vec2 {
        x: x as f32,
        y: y as f32,
    }
}

fn estimate_entities_capacity(entities: Option<&[&live::Entity]>) -> usize {
    let Some(list) = entities else {
        return 0;
    };
    let mut cap = list.len().saturating_mul(128);
    for e in list {
        if let Some(live::Payload::Weather(w)) = &e.payload
            && let Some(c) = &w.clouds
        {
            cap = cap
                .saturating_add(c.cover.as_ref().map_or(0, Vec::len))
                .saturating_add(c.low.as_ref().map_or(0, Vec::len))
                .saturating_add(128);
        }
    }
    cap
}

fn estimate_owned_entities_capacity(entities: Option<&[live::Entity]>) -> usize {
    let Some(list) = entities else {
        return 0;
    };
    let mut cap = list.len().saturating_mul(128);
    for e in list {
        if let Some(live::Payload::Weather(w)) = &e.payload
            && let Some(c) = &w.clouds
        {
            cap = cap
                .saturating_add(c.cover.as_ref().map_or(0, Vec::len))
                .saturating_add(c.low.as_ref().map_or(0, Vec::len))
                .saturating_add(128);
        }
    }
    cap
}

/// Serialises a server message into one binary WebSocket frame.
pub fn encode_server(msg: &ServerMessage) -> Vec<u8> {
    Builder::new().finish(msg, None).to_vec()
}

/// Serialises a `Snapshot` directly from borrowed entity references (without cloning entities).
pub fn encode_snapshot(
    seq: u64,
    area: Option<live::Rect>,
    entities: Option<&[&live::Entity]>,
) -> Vec<u8> {
    let cap = 128usize.saturating_add(estimate_entities_capacity(entities));
    let mut builder = Builder::with_capacity(cap);
    let snap = live::Snapshot::create(&mut builder, seq, area, entities);
    let body = live::ServerBody::create_snapshot(&mut builder, snap);
    let msg = live::ServerMessage::create(&mut builder, body);
    builder.finish(msg, None).to_vec()
}

/// Serialises a `Delta` directly from borrowed entity references (without cloning entities).
pub fn encode_delta(
    seq: u64,
    upserts: Option<&[&live::Entity]>,
    removals: Option<&[u64]>,
) -> Vec<u8> {
    let cap = 96usize
        .saturating_add(estimate_entities_capacity(upserts))
        .saturating_add(removals.map_or(0, |r| r.len().saturating_mul(8)));
    let mut builder = Builder::with_capacity(cap);
    let delta = live::Delta::create(&mut builder, seq, upserts, removals);
    let body = live::ServerBody::create_delta(&mut builder, delta);
    let msg = live::ServerMessage::create(&mut builder, body);
    builder.finish(msg, None).to_vec()
}

fn read_u16_le(bytes: &[u8], off: usize) -> Option<u16> {
    bytes
        .get(off..off.checked_add(2)?)?
        .try_into()
        .ok()
        .map(u16::from_le_bytes)
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    bytes
        .get(off..off.checked_add(4)?)?
        .try_into()
        .ok()
        .map(u32::from_le_bytes)
}

fn read_i32_le(bytes: &[u8], off: usize) -> Option<i32> {
    bytes
        .get(off..off.checked_add(4)?)?
        .try_into()
        .ok()
        .map(i32::from_le_bytes)
}

/// Returns the byte offset of the 8-byte little-endian `seq` field inside a serialised
/// `ServerMessage` whose body is `Snapshot` or `Delta` and whose `seq` vtable slot is present.
///
/// Returns `None` for non-sequenced messages (`Heartbeat`, `Error`, empty body), malformed buffers,
/// or frames whose `seq` field was omitted as a FlatBuffers default (`0`) by [`encode_server`].
pub fn server_seq_offset(bytes: &[u8]) -> Option<usize> {
    let root_pos = usize::try_from(read_u32_le(bytes, 0)?).ok()?;
    let vtable_rel = read_i32_le(bytes, root_pos)?;
    let vtable_pos = usize::try_from(
        i64::try_from(root_pos)
            .ok()?
            .checked_sub(i64::from(vtable_rel))?,
    )
    .ok()?;
    let vtable_size = usize::from(read_u16_le(bytes, vtable_pos)?);
    let table_size = usize::from(read_u16_le(bytes, vtable_pos.checked_add(2)?)?);
    if vtable_size < 8
        || vtable_size % 2 != 0
        || vtable_pos.checked_add(vtable_size)? > bytes.len()
        || table_size < 4
        || root_pos.checked_add(table_size)? > bytes.len()
    {
        return None;
    }
    let tag_off = usize::from(read_u16_le(bytes, vtable_pos + 4)?);
    let val_off = usize::from(read_u16_le(bytes, vtable_pos + 6)?);
    if tag_off == 0 || val_off == 0 || tag_off >= table_size || val_off.checked_add(4)? > table_size
    {
        return None;
    }
    let tag = *bytes.get(root_pos.checked_add(tag_off)?)?;
    // Union ServerBody { Snapshot = 1, Delta = 2, Heartbeat = 3, Error = 4 }.
    if tag != 1 && tag != 2 {
        return None;
    }
    let body_ref_pos = root_pos.checked_add(val_off)?;
    let body_rel = usize::try_from(read_u32_le(bytes, body_ref_pos)?).ok()?;
    let body_pos = body_ref_pos.checked_add(body_rel)?;
    let body_vtable_rel = read_i32_le(bytes, body_pos)?;
    let body_vtable_pos = usize::try_from(
        i64::try_from(body_pos)
            .ok()?
            .checked_sub(i64::from(body_vtable_rel))?,
    )
    .ok()?;
    let bv_size = usize::from(read_u16_le(bytes, body_vtable_pos)?);
    let bt_size = usize::from(read_u16_le(bytes, body_vtable_pos.checked_add(2)?)?);
    if bv_size < 6
        || bv_size % 2 != 0
        || body_vtable_pos.checked_add(bv_size)? > bytes.len()
        || bt_size < 4
        || body_pos.checked_add(bt_size)? > bytes.len()
    {
        return None;
    }
    // Field 0 in both `Snapshot` and `Delta` is `seq: ulong`.
    let seq_off = usize::from(read_u16_le(bytes, body_vtable_pos + 4)?);
    if seq_off == 0 || seq_off.checked_add(8)? > bt_size {
        return None;
    }
    let seq_pos = body_pos.checked_add(seq_off)?;
    bytes.get(seq_pos..seq_pos.checked_add(8)?).map(|_| seq_pos)
}

/// Safely patches the 8-byte `seq` field at a previously validated `seq_offset`.
pub fn patch_server_seq_at(bytes: &mut [u8], seq_offset: usize, seq: u64) -> bool {
    let Some(end) = seq_offset.checked_add(8) else {
        return false;
    };
    let Some(slot) = bytes.get_mut(seq_offset..end) else {
        return false;
    };
    slot.copy_from_slice(&seq.to_le_bytes());
    true
}

/// Safely validates and patches the 8-byte `seq` field of a serialised `Snapshot` or `Delta`
/// buffer in-place. Returns `false` if the buffer does not carry a materialised `seq` slot.
pub fn patch_server_seq(bytes: &mut [u8], seq: u64) -> bool {
    let Some(off) = server_seq_offset(bytes) else {
        return false;
    };
    patch_server_seq_at(bytes, off, seq)
}

/// A pre-serialised `Snapshot` or `Delta` frame with a guaranteed 8-byte `seq` slot so per-session
/// sequence numbers (including `0 -> non-zero` and `non-zero -> 0`) can be patched in-place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeqFrame {
    bytes: Vec<u8>,
    seq_offset: usize,
}

impl SeqFrame {
    fn from_encoded(mut bytes: Vec<u8>, seq: u64) -> Self {
        let seq_offset = server_seq_offset(&bytes).expect("encoded template has seq slot");
        if seq == 0 {
            let ok = patch_server_seq_at(&mut bytes, seq_offset, 0);
            debug_assert!(ok);
        }
        Self { bytes, seq_offset }
    }

    /// Serialises a patchable `Snapshot` template from borrowed entities.
    pub fn snapshot(
        seq: u64,
        area: Option<live::Rect>,
        entities: Option<&[&live::Entity]>,
    ) -> Self {
        let bytes = encode_snapshot(seq.max(1), area, entities);
        Self::from_encoded(bytes, seq)
    }

    /// Serialises a patchable `Delta` template from borrowed entities.
    pub fn delta(seq: u64, upserts: Option<&[&live::Entity]>, removals: Option<&[u64]>) -> Self {
        let bytes = encode_delta(seq.max(1), upserts, removals);
        Self::from_encoded(bytes, seq)
    }

    /// Serialises a patchable template from an owned `ServerMessage` (`Snapshot` or `Delta`).
    /// Returns `None` for non-sequenced variants (`Heartbeat`, `Error`, or `body: None`).
    pub fn from_server_message(msg: &ServerMessage) -> Option<Self> {
        let cap = match msg.body.as_ref()? {
            live::ServerBody::Snapshot(s) => {
                128usize.saturating_add(estimate_owned_entities_capacity(s.entities.as_deref()))
            }
            live::ServerBody::Delta(d) => 96usize
                .saturating_add(estimate_owned_entities_capacity(d.upserts.as_deref()))
                .saturating_add(
                    d.removals
                        .as_deref()
                        .map_or(0, |r| r.len().saturating_mul(8)),
                ),
            live::ServerBody::Heartbeat(_) | live::ServerBody::Error(_) => return None,
        };
        let mut builder = Builder::with_capacity(cap);
        let (seq, body) = match msg.body.as_ref()? {
            live::ServerBody::Snapshot(s) => {
                let snap = live::Snapshot::create(
                    &mut builder,
                    s.seq.max(1),
                    s.area,
                    s.entities.as_deref(),
                );
                (s.seq, live::ServerBody::create_snapshot(&mut builder, snap))
            }
            live::ServerBody::Delta(d) => {
                let delta = live::Delta::create(
                    &mut builder,
                    d.seq.max(1),
                    d.upserts.as_deref(),
                    d.removals.as_deref(),
                );
                (d.seq, live::ServerBody::create_delta(&mut builder, delta))
            }
            live::ServerBody::Heartbeat(_) | live::ServerBody::Error(_) => return None,
        };
        let root = live::ServerMessage::create(&mut builder, body);
        let bytes = builder.finish(root, None).to_vec();
        Some(Self::from_encoded(bytes, seq))
    }

    /// Clones the template bytes and patches `seq` in-place.
    pub fn with_seq(&self, seq: u64) -> Vec<u8> {
        let mut out = self.bytes.clone();
        let ok = patch_server_seq_at(&mut out, self.seq_offset, seq);
        debug_assert!(ok);
        out
    }

    /// Returns the underlying template bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the byte offset of the 8-byte little-endian `seq` slot.
    pub fn seq_offset(&self) -> usize {
        self.seq_offset
    }

    /// Consumes the template and returns its underlying buffer.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Serialises a `Snapshot` or `Delta` message with a materialised `seq` slot (even when `seq == 0`)
/// so [`patch_server_seq`] can rewrite `seq` in-place for any `u64` value.
pub fn encode_server_template(msg: &ServerMessage) -> Option<Vec<u8>> {
    SeqFrame::from_server_message(msg).map(SeqFrame::into_bytes)
}

/// Serialises a client message into one binary WebSocket frame.
pub fn encode_client(msg: &ClientMessage) -> Vec<u8> {
    Builder::new().finish(msg, None).to_vec()
}

/// Zero-copy client frame reader (avoids boxing `Subscribe` / `Ping` on the server hot path).
pub fn decode_client_ref(bytes: &[u8]) -> Result<live::ClientMessageRef<'_>, planus::Error> {
    live::ClientMessageRef::read_as_root(bytes)
}

/// Parses and validates a client frame into owned types.
pub fn decode_client(bytes: &[u8]) -> Result<ClientMessage, planus::Error> {
    decode_client_ref(bytes)?.try_into()
}

fn too_many_entities_error(type_: &'static str, method: &'static str) -> planus::Error {
    planus::Error {
        source_location: planus::errors::ErrorLocation {
            type_,
            method,
            byte_offset: usize::MAX,
        },
        error_kind: planus::errors::ErrorKind::InvalidLength,
    }
}

/// Parses and validates a server frame into owned types, enforcing [`MAX_DECODED_ENTITIES`].
pub fn decode_server(bytes: &[u8]) -> Result<ServerMessage, planus::Error> {
    let root = live::ServerMessageRef::read_as_root(bytes)?;
    match root.body()? {
        Some(live::ServerBodyRef::Snapshot(s)) => {
            if let Some(entities) = s.entities()?
                && entities.len() > MAX_DECODED_ENTITIES
            {
                return Err(too_many_entities_error("Snapshot", "entities"));
            }
        }
        Some(live::ServerBodyRef::Delta(d)) => {
            if let Some(upserts) = d.upserts()?
                && upserts.len() > MAX_DECODED_ENTITIES
            {
                return Err(too_many_entities_error("Delta", "upserts"));
            }
            if let Some(removals) = d.removals()?
                && removals.len() > MAX_DECODED_ENTITIES
            {
                return Err(too_many_entities_error("Delta", "removals"));
            }
        }
        _ => {}
    }
    root.try_into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use live::*;

    #[test]
    fn ids_keep_kind_and_native_id() {
        let id = entity_id(Kind::Aircraft, 0xe4_8c_12);
        assert_eq!(Kind::of_id(id), Some(Kind::Aircraft));
        assert_eq!(id & 0xff_ffff, 0xe4_8c_12);
        assert_ne!(entity_id(Kind::Vessel, 7), entity_id(Kind::Aircraft, 7));
        assert_eq!(Kind::of_id(42), None);
    }

    #[test]
    fn matriz_is_the_origin() {
        let p = pos_from_lonlat(-46.78859, -24.18321);
        assert!(p.x.abs() < 0.01 && p.y.abs() < 0.01, "{p:?}");
    }

    #[test]
    fn server_message_round_trips() {
        let entity = Entity {
            id: entity_id(Kind::Vessel, 710_000_001),
            pos: Some(Vec2 { x: 12.5, y: 800.0 }),
            heading_deg: Some(90.0),
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1_700_000_000_000,
            payload: Some(Payload::Vessel(Box::new(Vessel {
                mmsi: 710_000_001,
                name: Some("TESTE".into()),
                ship_type: 70,
                nav_status: 0,
            }))),
        };
        let msg = ServerMessage {
            body: Some(ServerBody::Delta(Box::new(Delta {
                seq: 3,
                upserts: Some(vec![entity]),
                removals: Some(vec![9]),
            }))),
        };
        let bytes = encode_server(&msg);
        assert_eq!(decode_server(&bytes).unwrap(), msg);
    }

    #[test]
    fn client_message_round_trips_and_garbage_is_rejected() {
        let msg = ClientMessage {
            body: Some(ClientBody::Subscribe(Box::new(Subscribe {
                viewport: Some(Rect {
                    min_x: -100.0,
                    min_y: -50.0,
                    max_x: 100.0,
                    max_y: 50.0,
                }),
                zoom: 6.5,
            }))),
        };
        assert_eq!(decode_client(&encode_client(&msg)).unwrap(), msg);
        assert!(decode_client(&[1, 2, 3]).is_err());
    }

    #[test]
    fn car_entity_round_trips() {
        let entity = Entity {
            id: entity_id(Kind::Car, 42),
            pos: Some(Vec2 { x: 10.0, y: -25.0 }),
            heading_deg: Some(135.0),
            speed_ms: Some(11.1),
            altitude_m: None,
            updated_ms: 1_700_000_000_000,
            payload: Some(Payload::Car(Box::new(Car { style: 7 }))),
        };
        assert_eq!(Kind::of_id(entity.id), Some(Kind::Car));
        assert_eq!(
            Kind::of_payload(entity.payload.as_ref().unwrap()),
            Kind::Car
        );
        let msg = ServerMessage {
            body: Some(ServerBody::Delta(Box::new(Delta {
                seq: 9,
                upserts: Some(vec![entity]),
                removals: None,
            }))),
        };
        let bytes = encode_server(&msg);
        assert_eq!(decode_server(&bytes).unwrap(), msg);
    }

    #[test]
    fn delta_and_snapshot_seq_patch_round_trips_including_zero_to_nonzero() {
        let vessel = Entity {
            id: entity_id(Kind::Vessel, 710_000_001),
            pos: Some(Vec2 { x: 12.5, y: 800.0 }),
            heading_deg: Some(90.0),
            speed_ms: Some(4.5),
            altitude_m: None,
            updated_ms: 1_700_000_000_000,
            payload: Some(Payload::Vessel(Box::new(Vessel {
                mmsi: 710_000_001,
                name: Some("TESTE".into()),
                ship_type: 70,
                nav_status: 0,
            }))),
        };
        let weather = Entity {
            id: entity_id(Kind::Weather, 1),
            pos: Some(Vec2 { x: 0.0, y: 0.0 }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1_700_000_000_123,
            payload: Some(Payload::Weather(Box::new(Weather {
                temperature_c: Some(24.5),
                wind_speed_ms: Some(3.2),
                wind_from_deg: Some(140.0),
                cloud_cover_pct: Some(50.0),
                precipitation_mm_h: Some(0.0),
                wave_height_m: Some(1.2),
                sea_level_m: Some(0.1),
                is_day: Some(true),
                clouds: Some(Box::new(CloudMask {
                    image_ms: 1_700_000_000_000,
                    bbox: Some(LonLatBox {
                        west: -47.1,
                        south: -24.35,
                        east: -46.55,
                        north: -23.95,
                    }),
                    cols: 2,
                    rows: 2,
                    cover: Some(vec![10, 20, 30, 40]),
                    low: Some(vec![5, 10, 15, 20]),
                })),
            }))),
        };
        let entities = [&vessel, &weather];
        let removals = [entity_id(Kind::Aircraft, 99), entity_id(Kind::Vessel, 42)];

        // Test Delta template starting at seq = 0, patching 0 -> non-zero -> 0 -> u64::MAX.
        let mut delta_buf = SeqFrame::delta(0, Some(&entities), Some(&removals)).into_bytes();
        let test_seqs = [
            0u64,
            1,
            42,
            255,
            65_536,
            0x0123_4567_89ab_cdef,
            0,
            u64::MAX,
            7,
        ];
        for &seq in &test_seqs {
            assert!(patch_server_seq(&mut delta_buf, seq));
            let decoded = decode_server(&delta_buf).unwrap();
            assert_eq!(
                decoded,
                ServerMessage {
                    body: Some(ServerBody::Delta(Box::new(Delta {
                        seq,
                        upserts: Some(vec![vessel.clone(), weather.clone()]),
                        removals: Some(removals.to_vec()),
                    }))),
                }
            );
        }

        // Test empty Delta (no upserts, only removals, and empty slices).
        let empty_tmpl = SeqFrame::delta(0, Some(&[]), Some(&[]));
        for &seq in &test_seqs {
            let patched = empty_tmpl.with_seq(seq);
            let decoded = decode_server(&patched).unwrap();
            assert_eq!(
                decoded,
                ServerMessage {
                    body: Some(ServerBody::Delta(Box::new(Delta {
                        seq,
                        upserts: Some(vec![]),
                        removals: Some(vec![]),
                    }))),
                }
            );
        }

        // Test Snapshot template starting at seq = 0, patching 0 -> non-zero -> 0 -> u64::MAX.
        let area = Some(Rect {
            min_x: -1000.0,
            min_y: -500.0,
            max_x: 1000.0,
            max_y: 500.0,
        });
        let snap_tmpl = SeqFrame::snapshot(0, area, Some(&entities));
        for &seq in &test_seqs {
            let patched = snap_tmpl.with_seq(seq);
            assert_eq!(
                decode_server(&patched).unwrap(),
                ServerMessage {
                    body: Some(ServerBody::Snapshot(Box::new(Snapshot {
                        seq,
                        area,
                        entities: Some(vec![vessel.clone(), weather.clone()]),
                    }))),
                }
            );
        }

        // Test encode_server_template with owned ServerMessage starting at seq = 0.
        let owned_zero = ServerMessage {
            body: Some(ServerBody::Delta(Box::new(Delta {
                seq: 0,
                upserts: Some(vec![vessel.clone()]),
                removals: None,
            }))),
        };
        let mut tmpl_bytes = encode_server_template(&owned_zero).unwrap();
        assert_eq!(decode_server(&tmpl_bytes).unwrap(), owned_zero);
        assert!(patch_server_seq(&mut tmpl_bytes, 123_456_789));
        let Some(ServerBody::Delta(d)) = decode_server(&tmpl_bytes).unwrap().body else {
            panic!("expected Delta");
        };
        assert_eq!(d.seq, 123_456_789);
        assert_eq!(d.upserts, Some(vec![vessel]));
        assert_eq!(d.removals, None);

        // Non-sequenced messages, unmaterialised seq=0 from encode_server, and garbage fail safely.
        let hb = encode_server(&ServerMessage {
            body: Some(ServerBody::Heartbeat(Box::new(Heartbeat {
                server_time_ms: 1,
                nonce: Some(2),
                protocol_version: PROTOCOL_VERSION,
            }))),
        });
        assert_eq!(server_seq_offset(&hb), None);
        assert!(!patch_server_seq(&mut hb.clone(), 5));

        let omitted_zero = encode_server(&ServerMessage {
            body: Some(ServerBody::Delta(Box::new(Delta {
                seq: 0,
                upserts: None,
                removals: Some(vec![1]),
            }))),
        });
        assert_eq!(server_seq_offset(&omitted_zero), None);
        assert!(!patch_server_seq(&mut omitted_zero.clone(), 5));
        assert_eq!(server_seq_offset(&[]), None);
        assert_eq!(server_seq_offset(&[1, 2, 3, 4]), None);
        assert!(!patch_server_seq_at(&mut [0u8; 4], 0, 1));
    }

    #[test]
    fn decode_client_ref_reads_subscribe_and_ping_without_boxing() {
        let sub_bytes = encode_client(&ClientMessage {
            body: Some(ClientBody::Subscribe(Box::new(Subscribe {
                viewport: Some(Rect {
                    min_x: -10.0,
                    min_y: -20.0,
                    max_x: 30.0,
                    max_y: 40.0,
                }),
                zoom: 5.5,
            }))),
        });
        let r = decode_client_ref(&sub_bytes).unwrap();
        let Some(ClientBodyRef::Subscribe(s)) = r.body().unwrap() else {
            panic!("expected SubscribeRef");
        };
        let rect = Rect::from(s.viewport().unwrap().unwrap());
        assert_eq!(rect.min_x, -10.0);
        assert_eq!(rect.max_y, 40.0);
        assert_eq!(s.zoom().unwrap(), 5.5);

        let ping_bytes = encode_client(&ClientMessage {
            body: Some(ClientBody::Ping(Box::new(Ping { nonce: 98765 }))),
        });
        let r = decode_client_ref(&ping_bytes).unwrap();
        let Some(ClientBodyRef::Ping(p)) = r.body().unwrap() else {
            panic!("expected PingRef");
        };
        assert_eq!(p.nonce().unwrap(), 98765);
    }

    #[test]
    fn decode_server_rejects_excessive_entity_and_removal_counts() {
        let removals: Vec<u64> = (0..=(MAX_DECODED_ENTITIES as u64)).collect();
        let delta_bytes = encode_delta(1, None, Some(&removals));
        assert!(decode_server(&delta_bytes).is_err());

        let one = Entity {
            id: entity_id(Kind::Aircraft, 1),
            pos: Some(Vec2 { x: 0.0, y: 0.0 }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 1,
            payload: None,
        };
        let many: Vec<&Entity> = vec![&one; MAX_DECODED_ENTITIES + 1];
        let snap_bytes = encode_snapshot(1, None, Some(&many));
        assert!(decode_server(&snap_bytes).is_err());
    }
}
