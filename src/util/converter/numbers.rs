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

use songbird::id::{ChannelId, GuildId, UserId};
use std::num::NonZeroU64;

pub trait FromU64 {
    fn from_u64(id: u64) -> Self;
}

macro_rules! impl_from_u64 {
    ($($t:ty),*) => {
        $(impl FromU64 for $t {
            fn from_u64(id: u64) -> Self {
                Self::from(NonZeroU64::new(id).expect("ID cannot be zero"))
            }
        })*
    };
}

impl_from_u64!(GuildId, UserId, ChannelId);
