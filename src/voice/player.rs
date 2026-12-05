/*
 * Ibuki - Standalone Discord audio sending node written in Rust
 * Copyright (C) 2026 Deivu
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

use super::events::PlayerEvent;
use super::track::{EndReason, EndReasonCell, TrackControl};
use crate::CONFIG;
use crate::SCHEDULER;
use crate::filter::chain::driver_filters;
use crate::filter::library;
use crate::models::{
    ApiException, ApiNodeMessage, ApiPlayer, ApiPlayerEvents, ApiPlayerState, ApiTrackEnd,
    ApiTrackException, ApiVoiceData,
};
use crate::source::library::SOURCES;
use crate::ws::client::{SendConnectionMessage, WebSocketClient};
use anyhow::{Error, Result, anyhow};
use axum::extract::ws::Message;
use dashmap::DashMap;
use impero_filter::object::FilterObject;
use impero_source::api::ApiTrack;
use impero_source::util::decode_track;
use kameo::actor::{ActorRef, WeakActorRef};
use kameo::error::ActorStopReason;
use kameo::message::Context;
use kameo::{Actor, messages};
use serde_json::Value;
use songbird::Config as SongbirdConfig;
use songbird::ConnectionInfo;
use songbird::CoreEvent;
use songbird::Driver;
use songbird::Event;
use songbird::TrackEvent;
use songbird::driver::Bitrate;
use songbird::id::{ChannelId, GuildId, UserId};
use songbird::input::AsyncAdapterStream;
use songbird::input::AudioStream;
use songbird::input::Input;
use songbird::input::LiveInput;
use songbird::tracks::Track;
use songbird::tracks::TrackHandle;
use std::num::NonZeroU64;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const MIN_BITRATE: u64 = 64_000;
const MAX_BITRATE: u64 = 512_000;

pub struct PlayerOptions {
    pub websocket: WeakActorRef<WebSocketClient>,
    pub config: Option<SongbirdConfig>,
    pub user_id: UserId,
    pub guild_id: GuildId,
    pub server_update: ApiVoiceData,
    pub players: Arc<DashMap<GuildId, ActorRef<Player>>>,
}

pub struct Player {
    pub guild_id: GuildId,
    pub track: Option<ApiTrack>,
    pub volume: u32,
    pub paused: bool,
    pub state: ApiPlayerState,
    pub voice: ApiVoiceData,
    pub filters: FilterObject,
    internal: PlayerInternal,
}

#[derive(Debug)]
struct PlayerInternal {
    pub actor_ref: WeakActorRef<Player>,
    pub user_id: UserId,
    pub active: bool,
    pub websocket: WeakActorRef<WebSocketClient>,
    pub driver: Option<Driver>,
    pub handle: Option<TrackHandle>,
    pub current: Option<TrackControl>,
    pub players: Arc<DashMap<GuildId, ActorRef<Player>>>,
}

#[derive(Debug)]
pub enum PlayerUpdate {
    GuildId(GuildId),
    Track(Option<ApiTrack>),
    Volume(u32),
    Position(u32),
    Connected(bool),
    Paused(bool),
    Active(bool),
}

// note: kameo requires clone for their error trait -_-
#[derive(Clone, Debug)]
pub struct AnnoyingError {
    pub message: String,
    pub backtrace: Option<String>,
}

impl From<Error> for AnnoyingError {
    fn from(error: Error) -> Self {
        Self {
            message: error.to_string(),
            backtrace: None,
        }
    }
}

impl Actor for Player {
    type Args = PlayerOptions;
    type Error = AnnoyingError;

    async fn on_start(args: Self::Args, actor_ref: ActorRef<Self>) -> Result<Self, Self::Error> {
        let player = Player::new(args, actor_ref.downgrade()).await?;
        tracing::debug!("New Player Task spawned for GuildId: [{}]", player.guild_id);
        Ok(player)
    }

    async fn on_stop(
        &mut self,
        actor_ref: WeakActorRef<Self>,
        reason: ActorStopReason,
    ) -> Result<(), Self::Error> {
        if let Some(current) = self.internal.current.take() {
            current.end(EndReason::Cleanup);
        }

        if let Some(driver) = self.internal.driver.take().as_mut() {
            driver.stop();
            driver.leave();
        }
        self.state.connected = false;
        self.internal.active = false;
        self.internal
            .players
            .remove_if(&self.guild_id, |_, player| player.id() == actor_ref.id());
        tracing::debug!(
            "Stopped and cleaned up the Player Task for GuildId: [{}] Reason: [{}]",
            self.guild_id,
            reason
        );
        Ok(())
    }
}

impl From<&Player> for ApiPlayer {
    fn from(player: &Player) -> Self {
        Self {
            guild_id: player.guild_id.0.get(),
            track: player.track.clone(),
            volume: player.volume,
            paused: player.paused,
            state: player.state.clone(),
            voice: player.voice.clone(),
            filters: player.filters.clone(),
        }
    }
}

#[messages]
impl Player {
    pub async fn new(options: PlayerOptions, actor_ref: WeakActorRef<Player>) -> Result<Self> {
        let mut player = Player {
            guild_id: options.guild_id,
            track: None,
            volume: 100,
            paused: false,
            state: Default::default(),
            voice: options.server_update.clone(),
            filters: Default::default(),
            internal: PlayerInternal {
                actor_ref,
                user_id: options.user_id,
                active: false,
                websocket: options.websocket,
                driver: Default::default(),
                handle: None,
                current: None,
                players: options.players,
            },
        };

        player
            .connect(options.server_update, options.config)
            .await?;

        Ok(player)
    }

    #[message]
    pub fn is_active(&self) -> bool {
        self.internal.active
    }

    #[message]
    pub fn get_api_player_info(&self) -> ApiPlayer {
        self.into()
    }

    #[message]
    pub async fn get_track_handle(&self) -> Option<TrackHandle> {
        self.internal.handle.clone()
    }

    #[message]
    pub async fn get_driver(&self) -> Option<Driver> {
        self.internal.driver.clone()
    }

    #[message]
    pub async fn connect(
        &mut self,
        server_update: ApiVoiceData,
        config: Option<SongbirdConfig>,
    ) -> Result<()> {
        let channel_id = NonZeroU64::from_str(&server_update.channel_id)?;

        let connection = ConnectionInfo {
            channel_id: ChannelId::from(channel_id),
            endpoint: server_update.endpoint.to_owned(),
            guild_id: self.guild_id,
            session_id: server_update.session_id.to_owned(),
            token: server_update.token.to_owned(),
            user_id: self.internal.user_id,
        };

        let Some(driver) = self.internal.driver.as_mut() else {
            let mut config = config
                .unwrap_or_default()
                .use_softclip(false)
                .scheduler(SCHEDULER.to_owned());

            config = library::register_filters(config).await;

            let mut driver = Driver::new(config.clone());

            driver.set_bitrate(Bitrate::Max);

            driver.set_filters(driver_filters(&self.filters).await);

            driver.add_global_event(
                Event::Core(CoreEvent::DriverDisconnect),
                PlayerEvent::new(
                    Event::Core(CoreEvent::DriverDisconnect),
                    self.guild_id,
                    self.internal.user_id,
                    self.internal.actor_ref.clone(),
                ),
            );

            driver.add_global_event(
                Event::Periodic(
                    Duration::from_secs(CONFIG.player_update_secs.unwrap_or(5) as u64),
                    None,
                ),
                PlayerEvent::new(
                    Event::Periodic(Duration::from_secs(10), None),
                    self.guild_id,
                    self.internal.user_id,
                    self.internal.actor_ref.clone(),
                ),
            );

            let _ = self.internal.driver.insert(driver);

            return Box::pin(self.connect(server_update, Some(config))).await;
        };

        driver.connect(connection).await?;

        self.state.connected = true;
        self.voice = server_update.clone();

        Ok(())
    }

    #[message]
    pub async fn disconnect(&mut self) {
        if let Some(current) = self.internal.current.take() {
            current.end(EndReason::Cleanup);
        }

        if let Some(driver) = self.internal.driver.take().as_mut() {
            driver.stop();
            driver.leave();
        }

        self.state.connected = false;
        self.internal.active = false;
    }

    #[message(ctx)]
    pub async fn destroy(&mut self, ctx: &mut Context<Self, ()>) {
        ctx.stop();
    }

    #[message]
    pub async fn play(&mut self, encoded: String, user_data: Option<Value>) -> Result<()> {
        let info = decode_track(&encoded)?;

        let api_track = ApiTrack {
            encoded,
            info,
            plugin_info: None,
            user_data,
        };

        let (input, bitrate, cancel) = match Self::load(&api_track).await {
            Ok(loaded) => loaded,
            Err(error) => {
                self.track_failed(api_track, error).await;
                return Ok(());
            }
        };

        let mut track = Track::new_with_data(input, Arc::new(api_track));

        let volume = self.volume as f32 / 100.0;

        if volume != track.volume {
            track = track.volume(volume);
        }

        if self.paused {
            track = track.pause();
        }

        // todo: before sending the new track, we may want to send a replaced notification from here before playing the new track

        let driver = self
            .internal
            .driver
            .as_mut()
            .ok_or_else(|| anyhow!("No player driver found inside songbird"))?;

        driver.set_bitrate(bitrate);

        let control = TrackControl::new(cancel);

        let end_reason = control.end_reason();

        if let Some(previous) = self.internal.current.replace(control) {
            previous.end(EndReason::Replaced);
        }

        let track_handle = driver.play_only(track);

        track_handle.add_event(
            Event::Track(TrackEvent::Play),
            PlayerEvent::new(
                Event::Track(TrackEvent::Play),
                self.guild_id,
                self.internal.user_id,
                self.internal.actor_ref.clone(),
            ),
        )?;

        track_handle.add_event(
            Event::Track(TrackEvent::Pause),
            PlayerEvent::new(
                Event::Track(TrackEvent::Pause),
                self.guild_id,
                self.internal.user_id,
                self.internal.actor_ref.clone(),
            ),
        )?;

        track_handle.add_event(
            Event::Track(TrackEvent::Playable),
            PlayerEvent::new(
                Event::Track(TrackEvent::Playable),
                self.guild_id,
                self.internal.user_id,
                self.internal.actor_ref.clone(),
            ),
        )?;

        track_handle.add_event(
            Event::Track(TrackEvent::End),
            PlayerEvent::new(
                Event::Track(TrackEvent::End),
                self.guild_id,
                self.internal.user_id,
                self.internal.actor_ref.clone(),
            )
            .with_end_reason(end_reason),
        )?;

        let _ = self.internal.handle.insert(track_handle);

        Ok(())
    }

    #[message]
    pub async fn stop(&mut self) {
        if let Some(current) = self.internal.current.take() {
            current.end(EndReason::Stopped);
        }

        let Some(handle) = self.internal.handle.as_ref() else {
            return;
        };
        handle.stop().ok();
    }

    #[message]
    pub async fn seek(&mut self, position: u32) {
        if self.state.position == position
            || self
                .track
                .as_ref()
                .is_some_and(|track| track.info.length < position as u64)
        {
            return;
        }

        let Some(handle) = self.internal.handle.as_ref() else {
            return;
        };

        let result = handle
            .seek_async(Duration::from_millis(position as u64))
            .await;

        match result {
            Ok(_) => self.state.position = position,
            Err(error) => tracing::warn!(
                "Player with GuildId [{}] failed to seek to {}ms ({})",
                self.guild_id,
                position,
                error
            ),
        }
    }

    #[message]
    pub async fn pause(&mut self, pause: bool) {
        if self.paused == pause {
            return;
        }

        if let Some(handle) = self.internal.handle.as_ref() {
            let result = match pause {
                true => handle.pause(),
                false => handle.play(),
            };

            if result.is_err() {
                return;
            }
        }

        self.paused = pause;
    }

    #[message]
    pub async fn set_volume(&mut self, volume: f32) {
        if let Some(handle) = self.internal.handle.as_ref()
            && handle.set_volume(volume / 100.0).is_err()
        {
            return;
        }

        self.volume = volume as u32;
    }

    #[message]
    pub async fn set_filters(&mut self, filters: FilterObject) {
        if let Some(driver) = self.internal.driver.as_mut() {
            driver.set_filters(driver_filters(&filters).await);
        }

        self.filters = filters;
    }

    #[message]
    pub fn track_ended(&mut self, end_reason: EndReasonCell) {
        if let Some(current) = self
            .internal
            .current
            .take_if(|current| current.is(&end_reason))
        {
            current.end(EndReason::Finished);
        }

        if self.internal.current.is_some() {
            return;
        }

        if let Some(handle) = self.internal.handle.take() {
            handle.stop().ok();
        }

        self.update_from_internal_event(vec![
            PlayerUpdate::Active(false),
            PlayerUpdate::Track(None),
            PlayerUpdate::Position(0),
        ]);
    }

    #[message]
    pub fn update_from_internal_event(&mut self, updates: Vec<PlayerUpdate>) {
        for update in updates {
            match update {
                PlayerUpdate::GuildId(id) => self.guild_id = id,
                PlayerUpdate::Track(track) => self.track = track,
                PlayerUpdate::Volume(vol) => self.volume = vol,
                PlayerUpdate::Position(pos) => self.state.position = pos,
                PlayerUpdate::Connected(connected) => self.state.connected = connected,
                PlayerUpdate::Paused(paused) => self.paused = paused,
                PlayerUpdate::Active(active) => self.internal.active = active,
            }
        }
    }

    #[message]
    pub async fn send_to_player_websocket(&self, message: Message) {
        let Some(actor_ref) = self.internal.websocket.upgrade() else {
            return;
        };
        let Err(error) = actor_ref.ask(SendConnectionMessage { message }).await else {
            return;
        };
        tracing::warn!(
            "Player with GuildId [{}] failed to send message to websocket ({})",
            self.guild_id,
            error
        );
    }

    async fn load(api_track: &ApiTrack) -> Result<(Input, Bitrate, CancellationToken)> {
        let playable = SOURCES.fetch(api_track.clone()).await?;

        let bitrate = Self::source_bitrate(api_track, playable.byte_len());

        let cancel = playable.cancel_token();

        let adapter = AsyncAdapterStream::new(Box::new(playable), 128 * 1024);

        let input = Input::Live(
            LiveInput::Raw(AudioStream {
                input: Box::new(adapter),
            }),
            None,
        );

        Ok((input, bitrate, cancel))
    }

    fn source_bitrate(api_track: &ApiTrack, byte_len: Option<u64>) -> Bitrate {
        let length = api_track.info.length;

        let Some(byte_len) = byte_len.filter(|_| !api_track.info.is_stream && length > 0) else {
            return Bitrate::Max;
        };

        let bits = (byte_len * 8 * 1000 / length).clamp(MIN_BITRATE, MAX_BITRATE);

        Bitrate::Bits(bits as i32)
    }

    async fn track_failed(&self, track: ApiTrack, error: Error) {
        tracing::warn!(
            "Player with GuildId [{}] failed to load a track: {:#}",
            self.guild_id,
            error
        );

        let guild_id = self.guild_id.0.get();

        let events = [
            ApiPlayerEvents::TrackExceptionEvent(ApiTrackException {
                guild_id,
                track: track.clone(),
                exception: ApiException {
                    message: Some(error.to_string()),
                    severity: String::from("fault"),
                    cause: format!("{:#}", error),
                },
            }),
            ApiPlayerEvents::TrackEndEvent(ApiTrackEnd {
                guild_id,
                track,
                reason: EndReason::LoadFailed.as_str().to_owned(),
            }),
        ];

        for event in events {
            let Ok(serialized) = serde_json::to_string(&ApiNodeMessage::Event(Box::new(event)))
            else {
                continue;
            };

            self.send_to_player_websocket(Message::Text(serialized.into()))
                .await;
        }
    }
}
