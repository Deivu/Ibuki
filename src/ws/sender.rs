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

use axum::extract::ws::{Message as WebsocketMessage, WebSocket};
use futures::SinkExt;
use futures::stream::SplitSink;
use kameo::Actor;
use kameo::message::Context;
use kameo::message::Message as KameoMessage;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;
use tokio::time::{Duration, timeout};

const SEND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Actor)]
pub struct SenderActor {
    pub sink: SplitSink<WebSocket, WebsocketMessage>,
    pub dropped: Arc<AtomicBool>,
    pub send_failed: Arc<Notify>,
}
pub struct SendToWebsocket(pub WebsocketMessage);

impl KameoMessage<SendToWebsocket> for SenderActor {
    type Reply = ();

    async fn handle(
        &mut self,
        msg: SendToWebsocket,
        _: &mut Context<Self, Self::Reply>,
    ) -> Self::Reply {
        if self.dropped.load(Ordering::Acquire) {
            tracing::debug!("Sender skipped a message, the connection is dropped");
            return;
        }

        tracing::debug!("Sending message to WebSocket {:?}", msg.0);

        match timeout(SEND_TIMEOUT, self.sink.send(msg.0)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::error!("Error sending message to WebSocket {:?}", error);
                self.send_failed.notify_one();
            }
            Err(_) => {
                tracing::error!(
                    "Sending message to WebSocket timed out after {:?}",
                    SEND_TIMEOUT
                );
                self.send_failed.notify_one();
            }
        }
    }
}
