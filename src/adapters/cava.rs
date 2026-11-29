// SPDX-License-Identifier: GPL-3.0-or-later
//! Cava adapter: optional visualizer, on demand by default.

use super::{Adapter, AdapterCapabilities, ComponentKind};

pub struct CavaAdapter;

impl Adapter for CavaAdapter {
    fn name(&self) -> &'static str {
        "cava"
    }

    fn display_name(&self) -> &'static str {
        "Cava"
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
