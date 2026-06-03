use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::Extent3d};

use crate::{
    components::{GstVideoPlayer, VideoDespawnable, VideoLoadState},
    messages::VideoDespawnMessage,
    prelude::*,
};

macro_rules! init_image {
    ($frame:ident, $asset:ident, $asset_server:ident) => {
        let image = Image::new_fill(
            Extent3d {
                width: $frame.width,
                height: $frame.height,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            &$frame.bytes,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        );
        let handle = $asset_server.add(image);
        $asset.handles.push(handle);
    };
}

pub fn init(asset: &mut GstVideoAsset, asset_server: &Res<AssetServer>) {
    if asset.state != VideoLoadState::NotLoaded {
        return;
    }
    asset.state = VideoLoadState::Loading;

    for frame in asset.frames.iter() {
        init_image!(frame, asset, asset_server);
    }

    asset.state = VideoLoadState::Loaded;
}

pub fn init_step(asset: &mut GstVideoAsset, asset_server: &Res<AssetServer>) -> bool {
    if asset.state == VideoLoadState::Loaded {
        return true;
    }
    asset.state = VideoLoadState::Loading;

    let frame = &asset.frames[asset.handles.len()];
    init_image!(frame, asset, asset_server);

    if asset.frames.len() == asset.handles.len() {
        asset.state = VideoLoadState::Loaded;
        return true;
    }

    false
}

pub(crate) fn initialize(
    video_q: Query<(
        Option<(&GstVideoSprite, &mut Sprite)>,
        Option<(&GstVideoNode, &mut ImageNode)>,
        &mut GstVideoPlayer,
    )>,
    mut videos: ResMut<Assets<GstVideoAsset>>,
    asset_server: Res<AssetServer>,
) {
    for (sprite_opt, node_opt, mut player) in video_q {
        let handle = if let Some((sprite, _)) = sprite_opt {
            sprite.handle.clone()
        } else if let Some((node, _)) = node_opt {
            node.handle.clone()
        } else {
            panic!("a video player was inserted unexpectedly");
        };

        if let Some(asset) = videos.get_mut(&handle) {
            if !asset.handles.is_empty() {
                continue;
            }

            init(asset, &asset_server);
            let frame = asset.frames.first().unwrap();
            let handle = asset.handles.first().unwrap();

            if let Some((_, mut sprite)) = sprite_opt {
                sprite.image = handle.clone();
            } else if let Some((_, mut node)) = node_opt {
                node.image = handle.clone();
            }

            player.current = 0;
            player.timer = Timer::new(frame.duration, TimerMode::Repeating);
        }
    }
}

pub(crate) fn animate(
    video_q: Query<(
        Option<(&GstVideoSprite, &mut Sprite)>,
        Option<(&GstVideoNode, &mut ImageNode)>,
        &mut GstVideoPlayer,
    )>,
    videos: Res<Assets<GstVideoAsset>>,
    time: Res<Time>,
    mut writer: MessageWriter<VideoDespawnMessage>,
) {
    for (sprite_opt, node_opt, mut player) in video_q {
        let handle = if let Some((sprite, _)) = sprite_opt {
            sprite.handle.clone()
        } else if let Some((node, _)) = node_opt {
            node.handle.clone()
        } else {
            panic!("a video player was inserted unexpectedly");
        };

        if let Some(asset) = videos.get(&handle) {
            player.timer.tick(time.delta());
            if player.timer.is_finished() {
                player.current += 1;
                if player.current >= asset.frames.len() {
                    player.timer.pause();
                    writer.write(VideoDespawnMessage(handle.clone()));
                    return;
                }
                let frame = &asset.frames[player.current];
                let new_duration = frame.duration;
                player.timer.set_duration(new_duration);
                player.timer.reset();

                let handle = asset.handles[player.current].clone();
                if let Some((_, mut sprite)) = sprite_opt {
                    sprite.image = handle.clone();
                }
                if let Some((_, mut node)) = node_opt {
                    node.image = handle.clone();
                }
            }
        }
    }
}

pub(crate) fn despawn(
    mut commands: Commands,
    video_q: Query<
        (Option<&GstVideoSprite>, Option<&GstVideoNode>, Entity),
        With<VideoDespawnable>,
    >,
    mut reader: MessageReader<VideoDespawnMessage>,
) {
    for VideoDespawnMessage(handle) in reader.read() {
        for (sprite_opt, node_opt, entity) in video_q {
            let target_handle = if let Some(sprite) = sprite_opt {
                sprite.handle.clone()
            } else if let Some(node) = node_opt {
                node.handle.clone()
            } else {
                panic!("a video player was inserted unexpectedly");
            };

            if target_handle.id() == handle.id() {
                commands.entity(entity).despawn();
            }
        }
    }
}
