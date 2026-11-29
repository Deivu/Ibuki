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

use axum::http::{HeaderMap, HeaderValue};
use rand_agents::user_agent;
use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, ACCEPT_LANGUAGE, CACHE_CONTROL, CONNECTION, DNT, InvalidHeaderValue,
    PRAGMA, USER_AGENT,
};

pub fn generate_headers() -> Result<HeaderMap<HeaderValue>, InvalidHeaderValue> {
    let mut headers = HeaderMap::new();

    let user_agent = user_agent();

    headers.insert(CONNECTION, "keep-alive".parse()?);
    headers.insert(CACHE_CONTROL, "no-cache".parse()?);
    headers.insert(ACCEPT, "*/*".parse()?);
    headers.insert(USER_AGENT, user_agent.parse()?);
    headers.insert(DNT, "1".parse()?);
    headers.insert(ACCEPT_ENCODING, "gzip, deflate, br".parse()?);
    headers.insert(ACCEPT_LANGUAGE, "en-US;q=0.5,en;q=0.3".parse()?);
    headers.insert(PRAGMA, "no-cache".parse()?);

    Ok(headers)
}
