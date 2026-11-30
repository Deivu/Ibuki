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

use impero_source::runtime::logger::{LogLevel, PluginLogger};

#[derive(Clone)]
pub struct IbukiPluginLogger;

impl PluginLogger for IbukiPluginLogger {
    fn log(&self, name: &str, level: LogLevel, timestamp: u64, message: &[String]) {
        let message = message.join("\n");

        match level {
            LogLevel::Info => tracing::info!(name, timestamp, "{}", message),
            LogLevel::Debug => tracing::debug!(name, timestamp, "{}", message),
            LogLevel::Warn => tracing::warn!(name, timestamp, "{}", message),
            LogLevel::Error => tracing::error!(name, timestamp, "{}", message),
        }
    }
}
