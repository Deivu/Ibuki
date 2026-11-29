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

use crate::voice::player::Player;
use crate::ws::client::WebSocketClient;
use axum::extract::ws::{Message, WebSocket};
use dashmap::DashMap;
use futures::StreamExt;
use futures::stream::SplitStream;
use kameo::Actor;
use kameo::actor::{ActorRef, WeakActorRef};
use kameo::error::{ActorStopReason, Infallible};
use songbird::id::{GuildId, UserId};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

pub struct ReceiverActorArgs {
    pub stream: SplitStream<WebSocket>,
    pub client_ref: ActorRef<WebSocketClient>,
    pub dropped: Arc<AtomicBool>,
    pub send_failed: Arc<Notify>,
    pub user_id: UserId,
    pub players: Arc<DashMap<GuildId, ActorRef<Player>>>,
    pub resume: Arc<AtomicBool>,
    pub timeout: Arc<AtomicU32>,
}

pub struct ReceiverActor {
    handle: JoinHandle<()>,
}

impl Actor for ReceiverActor {
    type Args = ReceiverActorArgs;
    type Error = Infallible;

    async fn on_start(
        mut args: Self::Args,
        actor_ref: ActorRef<Self>,
    ) -> Result<ReceiverActor, Self::Error> {
        let handle = tokio::spawn(async move {
            loop {
                let message = tokio::select! {
                    message = args.stream.next() => message,
                    () = args.send_failed.notified() => None,
                };

                let Some(Ok(message)) = message else {
                    break;
                };

                match message {
                    Message::Close(close_frame) => {
                        tracing::info!("WebSocket closed: {:?}", close_frame);
                        break;
                    }
                    Message::Text(data) => {
                        tracing::debug!("Received message: {}", data);
                    }
                    Message::Ping(_) | Message::Pong(_) => {}
                    _ => {}
                }
            }

            args.dropped.store(true, Ordering::Release);

            let timeout = args.timeout.load(Ordering::Acquire);

            if args.resume.load(Ordering::Acquire) && timeout > 0 {
                tracing::info!("Connection can be resumed within {} seconds", timeout);
                tokio::time::sleep(tokio::time::Duration::from_secs(timeout as u64)).await;
            }

            // todo!() disconnect_all and clear refactor soon for clearer code
            args.players.clear();

            tracing::info!("Cleaned up WebSocket client for user {}", args.user_id);

            actor_ref.kill();
        });

        Ok(ReceiverActor { handle })
    }

    async fn on_stop(
        &mut self,
        _: WeakActorRef<Self>,
        reason: ActorStopReason,
    ) -> Result<(), Self::Error> {
        tracing::debug!("A receiver actor stopped due to {:?}", reason);
        self.handle.abort();
        Ok(())
    }
}
