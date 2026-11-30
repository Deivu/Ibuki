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

use super::library::FILTERS;
use impero_filter::object::{FilterObject, FilterValue};
use std::any::Any;

const PLUGIN_FILTERS: &str = "pluginFilters";

pub type DriverFilters = Vec<(String, Box<dyn Any + Send>)>;

pub async fn driver_filters(filters: &FilterObject) -> DriverFilters {
    FILTERS
        .names()
        .await
        .into_iter()
        .map(|name| {
            let value = filter_value(filters, &name).cloned().unwrap_or_default();

            (name, Box::new(value) as Box<dyn Any + Send>)
        })
        .collect()
}

pub async fn check_filters(filters: &FilterObject) -> Result<(), String> {
    let known = FILTERS.names().await;
    let plugin_filters = filters.get_object(PLUGIN_FILTERS);

    let requested = filters
        .iter()
        .filter(|(name, _)| *name != PLUGIN_FILTERS)
        .chain(plugin_filters.into_iter().flat_map(|plugin| plugin.iter()));

    for (name, _) in requested {
        if !known.iter().any(|known| known == name) {
            tracing::debug!(
                "Ignored filter:{}, known filters: [{}]",
                name,
                known.join(", ")
            );
        }
    }

    if let Some(plugin_filters) = plugin_filters {
        for (name, _) in plugin_filters.iter() {
            if filters.get(name).is_some() {
                // no duplicate filters, only one is used, which is the first one that appeared.
                continue;
            }
        }
    }

    for name in &known {
        if let Some(value) = filter_value(filters, name) {
            FILTERS
                .validate(name, value)
                .await
                .map_err(|error| error.to_string())?;
        }
    }

    Ok(())
}

fn filter_value<'a>(filters: &'a FilterObject, name: &str) -> Option<&'a FilterValue> {
    filters
        .get(name)
        .or_else(|| filters.get_object(PLUGIN_FILTERS)?.get(name))
}
