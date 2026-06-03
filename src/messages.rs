use bevy::prelude::*;

use crate::prelude::GstVideoAsset;

#[derive(Message)]
pub(crate) struct VideoDespawnMessage(pub Handle<GstVideoAsset>);
