use gstreamer as gst;

use bevy::prelude::*;

use crate::{
    components::{GstVideoAsset, GstVideoAssetLoader},
    messages::VideoDespawnMessage,
};

pub struct GstPlugin;
impl Plugin for GstPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        gst::init().unwrap();

        app.init_asset::<GstVideoAsset>()
            .init_asset_loader::<GstVideoAssetLoader>()
            .add_message::<VideoDespawnMessage>()
            .add_systems(
                Update,
                (
                    crate::systems::initialize,
                    crate::systems::animate,
                    crate::systems::despawn,
                )
                    .chain(),
            );
    }
}
