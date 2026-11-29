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

use crate::CONFIG;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub async fn censor(mut request: Request, next: Next) -> Response {
    if let Some(value) = request.headers_mut().get_mut("Authorization") {
        value.set_sensitive(true);
    }

    next.run(request).await
}

#[tracing::instrument]
pub async fn authenticate(request: Request, next: Next) -> Response {
    let Some(auth) = request
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
    else {
        tracing::warn!("Missing auth header");

        return StatusCode::UNAUTHORIZED.into_response();
    };

    if auth != CONFIG.authorization {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    next.run(request).await
}
