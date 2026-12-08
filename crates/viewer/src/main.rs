//! Itaverso viewer: Bevy on wasm32, WebGPU or WebGL2 (one build per backend), showing the
//! real map pyramid (#36) with the POC's pan / zoom, tile streaming and stats.
//!
//! See `README.md` in this directory and `docs/research/viewer-poc-protocol.md`.

mod beach_life;
mod buses;
mod camera;
mod cars;
mod easter_eggs;
mod light;
mod live;
mod occlusion;
mod paper;
mod planes;
mod platform;
mod roads_debug;
mod ships;
mod sky;
mod stats;
mod tide;
mod tiles;
mod vehicles;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;

/// Sequential update stages so chained system tuples stay within Bevy's 20-system tuple limit.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FrameStep {
    Core,
    Layers,
    Telemetry,
}
use bevy::sprite_render::Material2dPlugin;
use bevy::window::{PresentMode, WindowResolution};

use camera::{CamState, MainCam};
use platform::Params;

fn main() {
    let params = Params::load();
    let tile_set = tiles::TileSet::parse(&platform::tile_manifest());
    let cam = CamState::new(tile_set.bounds);
    let mut resolution = WindowResolution::default();
    if let Some(dpr) = params.dpr {
        resolution = resolution.with_scale_factor_override(dpr);
    }

    App::new()
        // same colour as the tiler's background, so undrawn areas and tile edges match
        .insert_resource(ClearColor(Color::srgb_u8(232, 228, 220)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Itaverso".into(),
                        canvas: Some("#bevy".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        present_mode: PresentMode::AutoVsync,
                        resolution,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    // Tiles are plain static files: never probe for `.meta` siblings
                    // (that would double the requests and spam 404s).
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(LogPlugin {
                    level: Level::WARN,
                    filter: "wgpu=error,naga=warn".into(),
                    ..default()
                }),
        )
        .add_plugins(Material2dPlugin::<vehicles::VehicleMaterial>::default())
        .add_plugins(Material2dPlugin::<paper::PaperMaterial>::default())
        .add_plugins(Material2dPlugin::<paper::FeatherMaterial>::default())
        .add_plugins(Material2dPlugin::<paper::FrameMaterial>::default())
        .add_plugins(Material2dPlugin::<light::LightMaterial>::default())
        .add_plugins(Material2dPlugin::<planes::PlaneMaterial>::default())
        .add_plugins(Material2dPlugin::<ships::ShipMaterial>::default())
        .add_plugins(Material2dPlugin::<buses::BusMaterial>::default())
        .add_plugins(Material2dPlugin::<cars::CarMaterial>::default())
        .add_plugins(Material2dPlugin::<easter_eggs::EggMaterial>::default())
        .add_plugins(Material2dPlugin::<sky::GroundMaterial>::default())
        .add_plugins(Material2dPlugin::<sky::AirMaterial>::default())
        .add_plugins(Material2dPlugin::<tide::TideMaterial>::default())
        .add_plugins(Material2dPlugin::<roads_debug::RoadsDebugMaterial>::default())
        .add_plugins(Material2dPlugin::<beach_life::BeachMaterial>::default())
        .insert_resource(params)
        .insert_resource(cam)
        .insert_resource(tile_set)
        .init_resource::<tiles::TileCache>()
        .init_resource::<stats::Startup>()
        .init_resource::<live::LiveStore>()
        .add_systems(PreStartup, occlusion::setup)
        .add_systems(
            Startup,
            (
                setup,
                paper::setup,
                light::setup,
                planes::setup,
                ships::setup,
                buses::setup,
                cars::setup,
                easter_eggs::setup,
                sky::setup,
                tide::setup,
                roads_debug::setup,
                beach_life::setup,
                vehicles::setup_fleet,
            ),
        )
        .configure_sets(
            Update,
            (FrameStep::Core, FrameStep::Layers, FrameStep::Telemetry).chain(),
        )
        .add_systems(
            Update,
            (
                camera::update_viewport,
                camera::handle_input,
                camera::bench_path,
                tiles::stream_tiles,
                occlusion::update,
                camera::sync_cameras,
                camera::report_view,
                live::pump,
            )
                .chain()
                .before(FrameStep::Core),
        )
        .add_systems(
            Update,
            (
                roads_debug::update.run_if(|p: Res<Params>| p.debug_roads),
                paper::toggle,
                light::update,
            )
                .chain()
                .in_set(FrameStep::Core),
        )
        .add_systems(
            Update,
            (
                ships::draw,
                buses::draw,
                cars::draw,
                easter_eggs::draw,
                planes::draw,
                sky::update,
                tide::update,
                beach_life::update,
                vehicles::simulate,
            )
                .chain()
                .in_set(FrameStep::Layers),
        )
        .add_systems(Update, stats::collect.in_set(FrameStep::Telemetry))
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        bevy::render::view::Msaa::Off,
        bevy::render::view::Tonemapping::None,
        MainCam,
    ));
}
