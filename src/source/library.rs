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

use super::adapter::IbukiPluginLogger;
use crate::CONFIG;
use impero_source::error::PluginErrorKind;
use impero_source::runtime::library::SourceLibrary;
use std::env::current_dir;
use std::sync::LazyLock;
use tokio::fs;

pub static SOURCES: LazyLock<SourceLibrary> = LazyLock::new(SourceLibrary::default);

pub async fn load_sources() {
    let directory = match current_dir() {
        Ok(directory) => directory.join("plugins").join("sources"),
        Err(error) => {
            tracing::error!(
                "Failed to read the current directory, sources are unavailable: {}",
                error
            );
            return;
        }
    };

    if let Err(error) = fs::create_dir_all(&directory).await {
        tracing::error!(
            path = %directory.display(),
            "Failed to create the source plugin directory: {}",
            error
        );
        return;
    }

    let reports = match SOURCES
        .load(&directory, &CONFIG.plugins, IbukiPluginLogger)
        .await
    {
        Ok(reports) => reports,
        Err(error) => {
            tracing::error!(
                path = %directory.display(),
                "Failed to read the source plugin directory: {}",
                error
            );
            return;
        }
    };

    for report in reports {
        if !report.unavailable_mirrors.is_empty() {
            let mirrors = report
                .unavailable_mirrors
                .iter()
                .map(|mirror| mirror.search.as_str())
                .collect::<Vec<_>>()
                .join(", ");

            tracing::warn!(
                path = %report.path.display(),
                "No loaded source plugin supports mirrors: {}",
                mirrors
            );
        }

        match report.result {
            Ok(name) => tracing::info!(name, path = %report.path.display(), "Loaded source plugin"),
            Err(error) if error.kind == PluginErrorKind::Disabled => tracing::info!(
                path = %report.path.display(),
                "Skipped source plugin: {}",
                error.message
            ),
            Err(error) => tracing::error!(
                path = %report.path.display(),
                "Failed to load source plugin: {}",
                error
            ),
        }
    }
}
