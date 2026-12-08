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

/// Serialises a server message into one binary WebSocket frame.
pub fn encode_server(msg: &ServerMessage) -> Vec<u8> {
    Builder::new().finish(msg, None).to_vec()
}

/// Serialises a client message into one binary WebSocket frame.
pub fn encode_client(msg: &ClientMessage) -> Vec<u8> {
    Builder::new().finish(msg, None).to_vec()
}

/// Parses and validates a client frame into owned types.
pub fn decode_client(bytes: &[u8]) -> Result<ClientMessage, planus::Error> {
    live::ClientMessageRef::read_as_root(bytes)?.try_into()
}

/// Parses and validates a server frame into owned types.
pub fn decode_server(bytes: &[u8]) -> Result<ServerMessage, planus::Error> {
    live::ServerMessageRef::read_as_root(bytes)?.try_into()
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
}
