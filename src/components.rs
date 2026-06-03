use anyhow::{Ok, anyhow};
use bevy::{asset::AssetLoader, prelude::*};
use gstreamer::{
    Caps, ElementFactory, State,
    glib::object::{Cast, ObjectExt},
    prelude::ElementExt,
};
use gstreamer_app::AppSink;
use gstreamer_video::VideoInfo;
use url::Url;

use std::time::Duration;

#[derive(Component, Debug, Clone)]
pub struct GstVideoPlayer {
    pub current: usize,
    pub timer: Timer,
}

impl Default for GstVideoPlayer {
    fn default() -> Self {
        Self {
            current: 0,
            timer: Timer::new(Duration::from_millis(100), TimerMode::Repeating),
        }
    }
}

#[derive(Component, Debug, Clone)]
#[require(Sprite, GstVideoPlayer)]
pub struct GstVideoSprite {
    pub handle: Handle<GstVideoAsset>,
}

#[derive(Component, Debug, Clone)]
#[require(ImageNode, GstVideoPlayer)]
pub struct GstVideoNode {
    pub handle: Handle<GstVideoAsset>,
}

macro_rules! add_new {
    () => {
        pub fn new(handle: Handle<GstVideoAsset>) -> Self {
            Self { handle }
        }
    };
}

impl GstVideoSprite {
    add_new!();
}

impl GstVideoNode {
    add_new!();
}

#[derive(Asset, TypePath, Debug, Default)]
pub struct GstVideoAsset {
    pub frames: Vec<GstVideoFrame>,
    pub handles: Vec<Handle<Image>>,
    pub times: Option<u32>,
    pub(crate) state: VideoLoadState,
}

#[derive(Component)]
pub struct VideoDespawnable;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum VideoLoadState {
    #[default]
    NotLoaded,
    Loading,
    Loaded
}

#[derive(Debug)]
pub struct GstVideoFrame {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub duration: Duration,
}

#[derive(TypePath, Debug, Default)]
pub struct GstVideoAssetLoader;

impl AssetLoader for GstVideoAssetLoader {
    type Asset = GstVideoAsset;
    type Settings = ();
    type Error = anyhow::Error;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &Self::Settings,
        _load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf).await?;

        let temp = bevy_tempfile_asset::components::temp(&buf)?;

        // extract Video
        let playbin = ElementFactory::make("playbin").build()?;
        let video_sink_el = ElementFactory::make("appsink").build()?;
        let appsink = video_sink_el
            .clone()
            .downcast::<AppSink>()
            .map_err(|_| anyhow!("failed to downcast to AppSink"))?;

        let caps = Caps::builder("video/x-raw").field("format", "RGBA").build();
        appsink.set_caps(Some(&caps));

        appsink.set_sync(false);
        appsink.set_max_buffers(1);
        appsink.set_drop(true);

        let audio_sink = ElementFactory::make("fakesink").build()?;

        playbin.set_property("uri", Url::from_file_path(temp.path()).unwrap().to_string());
        playbin.set_property("video-sink", &video_sink_el);
        playbin.set_property("audio-sink", &audio_sink);

        playbin.set_state(State::Playing)?;

        let mut frames = Vec::new();

        let mut previous_ns = 0_u64;
        while let Result::Ok(sample) = appsink.pull_sample() {
            let caps = sample.caps().ok_or_else(|| anyhow!("sample has no caps"))?;
            let info = VideoInfo::from_caps(caps)?;

            let width = info.width();
            let height = info.height();
            let stride = info.stride()[0] as usize;
            let row_bytes = width as usize * 4;

            let buf = sample
                .buffer()
                .ok_or_else(|| anyhow!("sample has no buffer"))?;
            let map = buf.map_readable()?;
            let data = map.as_slice();

            let mut bytes = vec![0_u8; row_bytes * height as usize];
            for y in 0..height as usize {
                let src_start = y * stride;
                let src_end = src_start + row_bytes;
                let dst_start = y * row_bytes;
                let dst_end = dst_start + row_bytes;
                bytes[dst_start..dst_end].copy_from_slice(&data[src_start..src_end]);
            }

            let pts_ns = sample
                .buffer()
                .and_then(|b| b.pts())
                .map(|t| t.nseconds())
                .unwrap_or(0);

            let duration = Duration::from_nanos(pts_ns - previous_ns);
            previous_ns = pts_ns;

            frames.push(GstVideoFrame {
                duration,
                width,
                height,
                bytes,
            });
        }

        playbin.set_state(State::Null)?;

        Ok(GstVideoAsset { frames, ..default() })
    }
}
