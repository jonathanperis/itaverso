//! Viewport filtering: which entities a subscription receives.

use itaverso_proto::live::{Entity, Payload, Rect, Subscribe};

/// The margin added on each side of the subscribed viewport: a fraction of its larger side, at
/// least [`MIN_MARGIN_PX`]. Entities just outside the view are sent too, so panning a little does
/// not make them pop in late.
pub const MARGIN_FRACTION: f32 = 0.10;
pub const MIN_MARGIN_PX: f32 = 256.0;

/// The filter of one subscription: the viewport grown by the margin, in canvas px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub rect: Rect,
}

impl Area {
    /// Validates a Subscribe and grows its viewport by the margin.
    pub fn from_subscribe(sub: &Subscribe, max_side_px: f32) -> Result<Self, String> {
        Self::from_rect_and_zoom(sub.viewport, sub.zoom, max_side_px)
    }

    /// Validates a raw `(viewport, zoom)` pair (used by zero-alloc `SubscribeRef` decoding) and
    /// grows the viewport by the margin.
    pub fn from_rect_and_zoom(
        viewport: Option<Rect>,
        zoom: f32,
        max_side_px: f32,
    ) -> Result<Self, String> {
        let r = viewport.ok_or("Subscribe has no viewport")?;
        let vals = [r.min_x, r.min_y, r.max_x, r.max_y, zoom];
        if !vals.iter().all(|v| v.is_finite()) {
            return Err("viewport and zoom must be finite".into());
        }
        let (w, h) = (r.max_x - r.min_x, r.max_y - r.min_y);
        if w <= 0.0 || h <= 0.0 {
            return Err(format!("empty or inverted viewport {w} x {h} px"));
        }
        if w > max_side_px || h > max_side_px {
            return Err(format!(
                "viewport {w} x {h} px is larger than {max_side_px} px"
            ));
        }
        let m = (w.max(h) * MARGIN_FRACTION).max(MIN_MARGIN_PX);
        Ok(Self {
            rect: Rect {
                min_x: r.min_x - m,
                min_y: r.min_y - m,
                max_x: r.max_x + m,
                max_y: r.max_y + m,
            },
        })
    }

    /// Whether the subscription should hold this entity. Weather/tide points are global (one
    /// value for the whole town) and always pass; anything else needs a position inside the area.
    pub fn contains(&self, e: &Entity) -> bool {
        if matches!(e.payload, Some(Payload::Weather(_))) {
            return true;
        }
        e.pos.is_some_and(|p| {
            p.x >= self.rect.min_x
                && p.x < self.rect.max_x
                && p.y >= self.rect.min_y
                && p.y < self.rect.max_y
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use itaverso_proto::live::{Aircraft, Vec2};

    pub fn entity(id: u64, x: f32, y: f32) -> Entity {
        Entity {
            id,
            pos: Some(Vec2 { x, y }),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 0,
            payload: Some(Payload::Aircraft(Box::new(Aircraft {
                icao24: id as u32,
                callsign: None,
                type_code: None,
                on_ground: false,
            }))),
        }
    }

    fn sub(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Subscribe {
        Subscribe {
            viewport: Some(Rect {
                min_x,
                min_y,
                max_x,
                max_y,
            }),
            zoom: 7.0,
        }
    }

    #[test]
    fn margin_is_ten_percent_or_256_px() {
        let small = Area::from_subscribe(&sub(0.0, 0.0, 1000.0, 500.0), 1e6).unwrap();
        assert_eq!(small.rect.min_x, -256.0);
        assert_eq!(small.rect.max_y, 756.0);
        let big = Area::from_subscribe(&sub(0.0, 0.0, 10_000.0, 2_000.0), 1e6).unwrap();
        assert_eq!(big.rect.min_x, -1000.0);
        assert_eq!(big.rect.max_y, 3000.0);
    }

    #[test]
    fn filter_keeps_inside_and_margin_drops_outside() {
        let a = Area::from_subscribe(&sub(0.0, 0.0, 1000.0, 1000.0), 1e6).unwrap();
        assert!(a.contains(&entity(1, 500.0, 500.0)));
        assert!(a.contains(&entity(2, -200.0, 1200.0)), "inside the margin");
        assert!(!a.contains(&entity(3, -300.0, 500.0)));
        assert!(
            !a.contains(&entity(4, 500.0, 1256.0)),
            "max edge is exclusive"
        );
        let mut no_pos = entity(5, 0.0, 0.0);
        no_pos.pos = None;
        assert!(!a.contains(&no_pos));
    }

    #[test]
    fn weather_is_global() {
        let a = Area::from_subscribe(&sub(0.0, 0.0, 10.0, 10.0), 1e6).unwrap();
        let mut w = entity(6, 90_000.0, 90_000.0);
        w.payload = Some(Payload::Weather(Box::default()));
        assert!(a.contains(&w));
    }

    #[test]
    fn bad_viewports_are_rejected() {
        assert!(Area::from_subscribe(&sub(0.0, 0.0, 0.0, 10.0), 1e6).is_err());
        assert!(Area::from_subscribe(&sub(10.0, 0.0, 0.0, 10.0), 1e6).is_err());
        assert!(Area::from_subscribe(&sub(0.0, f32::NAN, 10.0, 10.0), 1e6).is_err());
        assert!(Area::from_subscribe(&sub(0.0, 0.0, 2e6, 10.0), 1e6).is_err());
        let mut no_rect = sub(0.0, 0.0, 1.0, 1.0);
        no_rect.viewport = None;
        assert!(Area::from_subscribe(&no_rect, 1e6).is_err());
        let mut inf_zoom = sub(0.0, 0.0, 1.0, 1.0);
        inf_zoom.zoom = f32::INFINITY;
        assert!(Area::from_subscribe(&inf_zoom, 1e6).is_err());
    }
}
