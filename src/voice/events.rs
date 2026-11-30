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

use super::player::{
    Destroy, GetApiPlayerInfo, GetDriver, GetTrackHandle, Player, PlayerUpdate,
    SendToPlayerWebsocket, Stop, TrackEnded, UpdateFromInternalEvent,
};
use super::track::{EndReason, EndReasonCell};
use crate::models::{
    ApiNodeMessage, ApiPlayerEvents, ApiPlayerUpdate, ApiTrackEnd, ApiTrackStart,
    ApiWebSocketClosed,
};
use async_trait::async_trait;
use axum::extract::ws::{Message, Utf8Bytes};
use impero_source::api::ApiTrack;
use kameo::actor::{ActorRef, WeakActorRef};
use songbird::CoreEvent;
use songbird::Driver;
use songbird::Event;
use songbird::EventContext;
use songbird::EventHandler;
use songbird::TrackEvent;
use songbird::events::context_data::DisconnectReason;
use songbird::id::{GuildId, UserId};
use songbird::model::CloseCode;
use songbird::tracks::{TrackHandle, TrackState};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// note: i need to merge the models at some point, right now they are separated by impero & ibuki

enum DataResult {
    // probably usable in future
    #[allow(dead_code)]
    Track(TrackState, Arc<ApiTrack>),
    Disconnect(i32, String),
    Empty,
}

#[derive(Clone)]
pub struct PlayerEvent {
    pub user_id: UserId,
    pub guild_id: GuildId,
    pub event: Event,
    pub player_ref: WeakActorRef<Player>,
    pub fired: Arc<AtomicBool>,
    pub end_reason: Option<EndReasonCell>,
}

impl PlayerEvent {
    pub fn new(
        event: Event,
        guild_id: GuildId,
        user_id: UserId,
        player_ref: WeakActorRef<Player>,
    ) -> Self {
        Self {
            user_id,
            guild_id,
            event,
            player_ref,
            fired: Arc::new(AtomicBool::new(false)),
            end_reason: None,
        }
    }

    pub fn with_end_reason(mut self, end_reason: EndReasonCell) -> Self {
        self.end_reason = Some(end_reason);
        self
    }
    pub async fn get_driver(&self) -> Option<Driver> {
        self.get_actor_ref()?.ask(GetDriver).await.ok()?
    }

    pub async fn get_track_handle(&self) -> Option<TrackHandle> {
        self.get_actor_ref()?.ask(GetTrackHandle).await.ok()?
    }

    pub fn get_actor_ref(&self) -> Option<ActorRef<Player>> {
        self.player_ref.upgrade().clone()
    }

    pub async fn stop(&self) -> Option<()> {
        self.get_actor_ref()?.ask(Stop).await.ok()
    }

    pub async fn destroy(&self) -> Option<()> {
        self.get_actor_ref()?.ask(Destroy).await.ok()
    }

    pub async fn send_to_websocket(&self, message: Message) -> Option<()> {
        self.get_actor_ref()?
            .ask(SendToPlayerWebsocket { message })
            .await
            .ok()
    }
}

#[async_trait]
impl EventHandler for PlayerEvent {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        let mut data_result = DataResult::Empty;

        match ctx {
            EventContext::Track([(state, handle)]) => {
                let state = state.to_owned().clone();

                let track = handle.data::<ApiTrack>();

                data_result = DataResult::Track(state, track);
            }
            EventContext::DriverDisconnect(info) => {
                let (code, message) = {
                    // todo: make this have the enum as reason
                    if let Some(DisconnectReason::WsClosed(Some(code))) = info.reason {
                        match &code {
                            CloseCode::UnknownOpcode => (4001, "Unknown Op Code"),
                            CloseCode::InvalidPayload => (4002, "Invalid Payload"),
                            CloseCode::NotAuthenticated => (4003, "Not Authenticated"),
                            CloseCode::AuthenticationFailed => (4004, "Authentication Failed"),
                            CloseCode::AlreadyAuthenticated => (4005, "Already Authenticated"),
                            CloseCode::SessionInvalid => (4006, "Session Invalid"),
                            CloseCode::SessionTimeout => (4009, "Session Timeout"),
                            CloseCode::ServerNotFound => (4011, "Server Not Found"),
                            CloseCode::UnknownProtocol => (4012, "Unknown Protocol"),
                            CloseCode::Disconnected => (4014, "Disconnected"),
                            CloseCode::VoiceServerCrash => (4015, "Voice Server Crash"),
                            CloseCode::UnknownEncryptionMode => (4016, "Unknown Encryption Mode"),
                            CloseCode::DaveProtocolRequired => (4017, "Dave Protocol Required"),
                            CloseCode::BadRequest => (4020, "Bad Request"),
                            CloseCode::RateLimited => (4021, "Rate Limited"),
                            CloseCode::CallTerminated => (4022, "Call Terminated"),
                        }
                    } else {
                        (1000, "Graceful close")
                    }
                };

                data_result = DataResult::Disconnect(code, message.to_string());
            }
            _ => {}
        };

        let player_event = self.clone();

        tokio::spawn(async move {
            handle_player_event(player_event, data_result).await;
        });

        None
    }
}

async fn handle_player_event(player_event: PlayerEvent, data_result: DataResult) -> Option<()> {
    let actor_ref = player_event.get_actor_ref()?;

    match player_event.event {
        Event::Periodic(_, _) => {
            let state = player_event
                .get_track_handle()
                .await?
                .get_info()
                .await
                .ok()?;

            let updates: Vec<PlayerUpdate> = vec![
                PlayerUpdate::Volume((state.volume * 100.0).round() as u32),
                PlayerUpdate::Position(state.position.as_millis() as u32),
            ];

            actor_ref
                .ask(UpdateFromInternalEvent { updates })
                .await
                .ok()?;

            let api_player = actor_ref.ask(GetApiPlayerInfo).await.ok()?;

            let data = ApiPlayerUpdate {
                guild_id: api_player.guild_id,
                state: api_player.state,
            };

            let serialized =
                serde_json::to_string(&ApiNodeMessage::PlayerUpdate(Box::new(data))).ok()?;

            player_event
                .send_to_websocket(Message::Text(Utf8Bytes::from(serialized)))
                .await;

            Some(())
        }
        Event::Track(event) => {
            let DataResult::Track(_, track) = data_result else {
                tracing::warn!("Expected DataResult::Track but got a different thing");
                return None;
            };

            match event {
                TrackEvent::Pause => {
                    let updates = vec![PlayerUpdate::Paused(true)];
                    actor_ref
                        .ask(UpdateFromInternalEvent { updates })
                        .await
                        .ok()?;
                    Some(())
                }
                TrackEvent::Play => {
                    let updates = vec![PlayerUpdate::Paused(false)];
                    actor_ref
                        .ask(UpdateFromInternalEvent { updates })
                        .await
                        .ok()?;
                    Some(())
                }
                TrackEvent::End => {
                    let end_reason = player_event.end_reason.clone()?;

                    let reason = EndReason::from_cell(&end_reason);

                    actor_ref.ask(TrackEnded { end_reason }).await.ok()?;

                    let event = ApiTrackEnd {
                        guild_id: player_event.guild_id.0.get(),
                        track: track.as_ref().clone(),
                        reason: reason.as_str().to_owned(),
                    };

                    let serialized = serde_json::to_string(&ApiNodeMessage::Event(Box::new(
                        ApiPlayerEvents::TrackEndEvent(event),
                    )))
                    .ok()?;

                    player_event
                        .send_to_websocket(Message::Text(Utf8Bytes::from(serialized)))
                        .await;

                    Some(())
                }
                TrackEvent::Playable => {
                    actor_ref
                        .ask(UpdateFromInternalEvent {
                            updates: vec![PlayerUpdate::Active(true)],
                        })
                        .await
                        .ok()?;
                    // ensures playable is only sent to client once
                    if player_event.fired.load(Ordering::Acquire) {
                        return None;
                    }
                    player_event.fired.swap(true, Ordering::Release);

                    actor_ref
                        .ask(UpdateFromInternalEvent {
                            updates: vec![PlayerUpdate::Track(Some(track.as_ref().clone()))],
                        })
                        .await
                        .ok()?;

                    let event = ApiTrackStart {
                        guild_id: player_event.guild_id.0.get(),
                        track: track.as_ref().clone(),
                    };

                    let serialized = serde_json::to_string(&ApiNodeMessage::Event(Box::new(
                        ApiPlayerEvents::TrackStartEvent(event),
                    )))
                    .ok()?;

                    player_event
                        .send_to_websocket(Message::Text(Utf8Bytes::from(serialized)))
                        .await;

                    Some(())
                }
                _ => None,
            }
        }
        Event::Core(CoreEvent::DriverDisconnect) => {
            actor_ref
                .ask(UpdateFromInternalEvent {
                    updates: vec![PlayerUpdate::Active(false)],
                })
                .await
                .ok()?;

            match data_result {
                DataResult::Disconnect(code, reason) => {
                    let event = ApiWebSocketClosed {
                        guild_id: player_event.guild_id.0.get(),
                        code: code as usize,
                        reason,
                        by_remote: code != 1000,
                    };

                    let serialized = serde_json::to_string(&ApiNodeMessage::Event(Box::new(
                        ApiPlayerEvents::WebSocketClosedEvent(event),
                    )));

                    if let Ok(serialized) = serialized {
                        player_event
                            .send_to_websocket(Message::Text(Utf8Bytes::from(serialized)))
                            .await;
                    }
                }
                _ => {
                    tracing::warn!("Expected DataResult::Disconnect but got a different thing");
                }
            }

            player_event.stop().await;
            player_event.destroy().await;

            Some(())
        }
        _ => None,
    }
}
