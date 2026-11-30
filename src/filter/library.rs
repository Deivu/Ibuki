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

use super::adapter::PluginFilter;
use impero_filter::library::{FilterLibrary, LoadedModule};
use songbird::Config;
use songbird::driver::{AudioFilter, FilterError};
use std::env::current_dir;
use std::sync::{Arc, LazyLock};
use tokio::fs;

pub static FILTERS: LazyLock<FilterLibrary> = LazyLock::new(FilterLibrary::default);

pub async fn load_filters() {
    let directory = match current_dir() {
        Ok(directory) => directory.join("plugins").join("filters"),
        Err(error) => {
            tracing::warn!(
                "Failed to read the current directory, filters are unavailable: {}",
                error
            );
            return;
        }
    };

    if let Err(error) = fs::create_dir_all(&directory).await {
        tracing::warn!(
            path = %directory.display(),
            "Failed to create the filter plugin directory: {}",
            error
        );
        return;
    }

    let reports = match FILTERS.load(&directory).await {
        Ok(reports) => reports,
        Err(error) => {
            tracing::warn!(
                path = %directory.display(),
                "Failed to read the filter plugin directory: {}",
                error
            );
            return;
        }
    };

    for report in reports {
        match report.result {
            Ok(name) => tracing::info!(name, path = %report.path.display(), "Loaded filter module"),
            Err(error) => tracing::warn!(
                path = %report.path.display(),
                "Failed to load filter module, skipping: {}",
                error
            ),
        }
    }

    if FILTERS.snapshot().await.modules.is_empty() {
        tracing::warn!("No filter module loaded, filters are unavailable");
    }
}

pub async fn register_filters(mut config: Config) -> Config {
    for module in FILTERS.snapshot().await.modules.iter() {
        for name in &module.names {
            let module = module.clone();
            let filter = name.clone();

            config = config.add_filter(name.as_str(), move || plugin_filter(&module, &filter));
        }
    }

    config
}

fn plugin_filter(
    module: &Arc<LoadedModule>,
    name: &str,
) -> Result<Box<dyn AudioFilter>, FilterError> {
    Ok(Box::new(PluginFilter(module.new_filter(name)?)))
}
