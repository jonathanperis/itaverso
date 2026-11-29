//! Day, golden hour, dusk and night from the real sun (#59).
//!
//! The sun's elevation over the Igreja Matriz comes from the NOAA formula in
//! [`itaverso_shared::sun`], and [`itaverso_shared::daylight::tint`] turns it into a linear-RGB
//! multiplier. One mesh over the drawn cells, just above the tiles and under the paper, feather
//! and frame, multiplies what the tiles drew by that colour (blend `dst × src`). So the drawing
//! itself is untouched, only tinted, and the paper (with its "em desenho" note), the map table
//! and the HTML chrome never are.
//!
//! The grade is refreshed every [`REFRESH_SECS`]; between refreshes nothing runs, and a refresh
//! only rewrites the one uniform when the colour changed. By day the tint is white, so the mesh
//! is hidden and costs nothing at all.
//!
//! `?time=2026-12-24T19:30-03:00` freezes the clock at that moment, to preview it
//! ([`itaverso_shared::daylight::parse_time`]; without an offset the time is Itanhaém's). It
//! needs no live server: everything is computed here.

use bevy::mesh::{Mesh2d, MeshVertexBufferLayoutRef};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, MeshMaterial2d,
};
use itaverso_shared::{daylight, sun};

use crate::paper::{cell_runs, quads_mesh};
use crate::platform::Params;
use crate::tiles::TileSet;

/// How often the sun is recomputed. Around sunset it drops about 0.25° a minute, so a 20 s step
/// changes the tint by under 1.5% (see the shared tests).
pub const REFRESH_SECS: f64 = 20.0;

/// The tint layer: above the tiles (z −100 and below), under the paper (−60). Sprites drawn
/// above it (the benchmark fleet at z 10, the `?debug=1` live markers at z 30) are not tinted:
/// neither is on the real map today. The live-layer sprites (#57 ships, #58 planes) must multiply
/// their colour by [`Daylight::tint`] themselves, as does the weather's air layer (#60, z 28);
/// its ground layer (shadows, fog) sits under this one at z −75, so it is tinted with the map.
const LIGHT_Z: f32 = -70.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct LightMaterial {
    /// rgb: linear multiplier; a unused.
    #[uniform(0)]
    pub tint: Vec4,
}

impl Material2d for LightMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/light.wesl".into()
    }
    // Blend puts it in the sorted transparent phase with the tiles, so it draws after them;
    // specialize() then swaps alpha blending for a multiply.
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
    fn specialize(
        _pipeline: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(target) = descriptor
            .fragment
            .as_mut()
            .and_then(|f| f.targets.first_mut())
            .and_then(|t| t.as_mut())
        {
            target.blend = Some(BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::Dst,
                    dst_factor: BlendFactor::Zero,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent {
                    src_factor: BlendFactor::Zero,
                    dst_factor: BlendFactor::One,
                    operation: BlendOperation::Add,
                },
            });
        }
        Ok(())
    }
}

/// The current light, for the stats HUD and the smoke test.
#[derive(Resource, Debug)]
pub struct Daylight {
    entity: Entity,
    material: Handle<LightMaterial>,
    /// When the grade was last computed, app seconds (`None` = never).
    last: Option<f64>,
    /// Unix seconds the light is computed for.
    pub unix_s: f64,
    pub elevation_deg: f64,
    pub tint: [f32; 3],
}

impl Daylight {
    pub fn stats_json(&self) -> String {
        let [r, g, b] = self.tint;
        format!(
            "{{\"t\":{:.0},\"elev\":{:.2},\"tint\":[{r:.3},{g:.3},{b:.3}]}}",
            self.unix_s, self.elevation_deg
        )
    }
}

pub fn setup(
    mut commands: Commands,
    set: Res<TileSet>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<LightMaterial>>,
) {
    let material = materials.add(LightMaterial { tint: Vec4::ONE });
    let mesh = quads_mesh(&cell_runs(&set, |x, y| set.cell_drawn(x, y)));
    let entity = commands
        .spawn((
            Mesh2d(meshes.add(mesh)),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, LIGHT_Z),
            Visibility::Hidden,
        ))
        .id();
    commands.insert_resource(Daylight {
        entity,
        material,
        last: None,
        unix_s: 0.0,
        elevation_deg: 90.0,
        tint: [1.0; 3],
    });
}

/// Recomputes the sun every [`REFRESH_SECS`] (or once, for a fixed `?time=`).
pub fn update(
    time: Res<Time<Real>>,
    params: Res<Params>,
    mut light: ResMut<Daylight>,
    mut materials: ResMut<Assets<LightMaterial>>,
    mut q: Query<&mut Visibility>,
) {
    let now = time.elapsed_secs_f64();
    match light.last {
        Some(_) if params.time.is_some() => return,
        Some(t) if now - t < REFRESH_SECS => return,
        _ => {}
    }
    light.last = Some(now);
    let unix_s = params
        .time
        .unwrap_or_else(|| crate::live::now_ms() / 1000.0);
    let (lon, lat) = daylight::TOWN;
    let elevation_deg = sun::position(unix_s, lon, lat).elevation_deg;
    let tint = daylight::tint(elevation_deg);
    light.unix_s = unix_s;
    light.elevation_deg = elevation_deg;
    if tint != light.tint
        && let Some(mut m) = materials.get_mut(&light.material)
    {
        m.tint = Vec3::from(tint).extend(1.0);
    }
    light.tint = tint;
    let v = if daylight::is_neutral(tint) {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    if let Ok(mut vis) = q.get_mut(light.entity)
        && *vis != v
    {
        *vis = v;
    }
}
