// SPDX-License-Identifier: GPL-3.0-or-later
//! Rofi adapter: on-demand launcher, no managed background process.

use super::{Adapter, AdapterCapabilities, ComponentKind};

pub struct RofiAdapter;

impl Adapter for RofiAdapter {
    fn name(&self) -> &'static str {
        "rofi"
    }

    fn display_name(&self) -> &'static str {
        "Rofi"
    }

    fn dotfile_target(&self) -> Option<&'static str> {
        Some("rofi")
    }

    fn kind(&self) -> ComponentKind {
        ComponentKind::OnDemand
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            on_demand: true,
            status_check: true,
            ..Default::default()
        }
    }
}
