use bevy::{platform::collections::HashMap, prelude::*, window::WindowResolution};
use bevy_pancam::{DirectionKeys, PanCam};
use ldtk_rust::bevy::{LdtkMap, LdtkPlugin};
use bevy_ecs_tilemap::prelude::*;

const LDTK_FILE_PATH: &str = "game_1-5-3.ldtk";

#[derive(Default, Component)]
pub struct LdtkMapConfig {
    pub selected_level: usize,
}

#[derive(Default, Component)]
pub struct LdtkMapHandle(pub Handle<LdtkMap>);

#[derive(Default, Bundle)]
pub struct LdtkMapBundle {
    pub ldtk_map: LdtkMapHandle,
    pub ldtk_map_config: LdtkMapConfig,
    pub transform: Transform,
    pub global_transform: GlobalTransform,
}

pub fn startup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handle = LdtkMapHandle(asset_server.load(LDTK_FILE_PATH));

    commands.spawn(LdtkMapBundle {
        ldtk_map: handle,
        ..Default::default()
    });
}

pub fn process_loaded_maps(
    mut commands: Commands,
    mut map_events: MessageReader<AssetEvent<LdtkMap>>,
    maps: Res<Assets<LdtkMap>>,
    mut query: Query<(Entity, &LdtkMapHandle, &LdtkMapConfig)>,
    new_maps: Query<&LdtkMapHandle, Added<LdtkMapHandle>>,
) -> Result<(), BevyError> {
    let mut changed_maps = Vec::<AssetId<LdtkMap>>::default();
    for event in map_events.read() {
        match event {
            AssetEvent::Added { id } => {
                changed_maps.push(*id);
            }
            AssetEvent::Modified { id } => {
                changed_maps.push(*id);
            }
            AssetEvent::Removed { id } => {
                // if mesh was modified and removed in the same update, ignore the modification
                // events are ordered so future modification events are ok
                changed_maps.retain(|changed_handle| changed_handle == id);
            }
            _ => continue,
        }
    }

    // If we have new map entities, add them to the changed_maps list
    for new_map_handle in new_maps.iter() {
        changed_maps.push(new_map_handle.0.id());
    }

    for changed_map in changed_maps.iter() {
        for (entity, map_handle, map_config) in query.iter_mut() {
            // only deal with currently changed map
            if map_handle.0.id() != *changed_map {
                continue;
            }

            if let Some(ldtk_map) = maps.get(&map_handle.0) {
                // Despawn all existing tilemaps for this LdtkMap
                commands.entity(entity).despawn_related::<Children>();

                // Pull out tilesets and their definitions into a new hashmap
                let mut tilesets = HashMap::new();
                ldtk_map.project.defs.tilesets.iter().for_each(|tileset| {
                    tilesets.insert(
                        tileset.uid,
                        (
                            ldtk_map.tilesets.get(&tileset.uid).unwrap().clone(),
                            tileset,
                        ),
                    );
                });

                let default_grid_size = ldtk_map.project.default_grid_size;
                let level = &ldtk_map.project.levels[map_config.selected_level];

                let world_x = level.world_x;
                let world_y = level.world_y.abs();

                let map_tile_count_x = (level.px_wid / default_grid_size) as u32;
                let map_tile_count_y = (level.px_hei / default_grid_size) as u32;

                let level_grid_offset_x =
                    ((world_x / level.px_wid) * (map_tile_count_x as i64 - 1)) as u32;
                let level_grid_offset_y =
                    (((world_y / level.px_hei) - 1) * (map_tile_count_y as i64 - 1)) as u32;

                let size = TilemapSize {
                    x: map_tile_count_x,
                    y: map_tile_count_y,
                };

                if level.layer_instances.as_ref().is_none() {
                    println!("No layers found in level!");
                    continue;
                } else {
                    println!(
                        "Found {} layers in level!",
                        level.layer_instances.as_ref().unwrap().len()
                    );
                }

                // We will create a tilemap for each layer in the following loop
                for (layer_id, layer) in level
                    .layer_instances
                    .as_ref()
                    .unwrap()
                    .iter()
                    .rev()
                    .enumerate()
                {
                    if let Some(uid) = layer.tileset_def_uid {
                        let (texture, tileset) = tilesets.get(&uid).unwrap().clone();

                        // Tileset-specific tilemap settings
                        let tile_size = TilemapTileSize {
                            x: tileset.tile_grid_size as f32,
                            y: tileset.tile_grid_size as f32,
                        };

                        // Pre-emptively create a map entity for tile creation
                        let map_entity = commands.spawn_empty().id();

                        // Create tiles for this layer from LDtk's grid_tiles and auto_layer_tiles
                        let mut storage = TileStorage::empty(size);

                        for tile in layer.grid_tiles.iter().chain(layer.auto_layer_tiles.iter()) {
                            let mut position = TilePos {
                                x: (tile.px[0] / default_grid_size) as u32,
                                y: (tile.px[1] / default_grid_size) as u32,
                            };
                            let flip_x = tile.f & 1 != 0;
                            let flip_y = tile.f & 2 != 0;
                            position.y = (map_tile_count_y - 1) - position.y;
                            let tile_entity = commands
                                .spawn(TileBundle {
                                    position,
                                    tilemap_id: TilemapId(map_entity),
                                    texture_index: TileTextureIndex(tile.t as u32),
                                    flip: TileFlip {
                                        x: flip_x,
                                        y: flip_y,
                                        d: false,
                                    },
                                    ..default()
                                })
                                .id();

                            storage.set(&position, tile_entity);
                        }

                        let grid_size = tile_size.into();
                        let map_type = TilemapType::default();

                        // Create the tilemap
                        commands.entity(map_entity).insert(TilemapBundle {
                            grid_size,
                            map_type,
                            size,
                            storage,
                            texture: TilemapTexture::Single(texture),
                            tile_size,
                            anchor: TilemapAnchor::Center,
                            transform: Transform::from_xyz(
                                (level.px_wid / 2) as f32 + level_grid_offset_x as f32,
                                (level.px_hei / 2) as f32 + level_grid_offset_y as f32,
                                layer_id as f32,
                            ),
                            ..default()
                        });
                    } 
                }
            }
        }
        println!("Finished processing maps");
    }
    Ok(())
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "title".to_string(),
                resolution: WindowResolution::new(1024, 768),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(LdtkPlugin)
        .add_plugins(TilemapPlugin)
        .add_systems(Startup, setup_camera)
        .add_systems(Startup, startup)
        .add_systems(Update, process_loaded_maps)
        .run();
}

pub fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        PanCam {
            mouse_wheel_sensitivity: 1.0,
            pinch_gesture_sensitivity: 1.0,
            // which buttons should drag the camera
            grab_buttons: vec![MouseButton::Middle], 
            // the keyboard buttons used to move the camera
            move_keys: DirectionKeys {
                up:    vec![],
                down:  vec![],
                left:  vec![],
                right: vec![],
            },
            // the speed for the keyboard movement
            speed: 400.,
            // when false, controls are disabled. See toggle example.
            enabled: false,
            // whether to zoom towards the mouse or the center of the screen
            zoom_to_cursor: true,
            // prevent the camera from zooming too far in
            min_scale: 0.1,
            // prevent the camera from zooming too far out
            max_scale: 40.,
            // minimum x position of the camera window
            min_x: f32::NEG_INFINITY,
            // maximum x position of the camera window
            max_x: f32::INFINITY,
            // minimum y position of the camera window
            min_y: f32::NEG_INFINITY,
            // maximum y position of the camera window
            max_y: f32::INFINITY,
        },
        Msaa::Off,
        Transform::from_translation(Vec3::new((370./2.) * 16., (280./2.) * 16., 0.)),
    ));
}