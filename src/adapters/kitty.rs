// SPDX-License-Identifier: GPL-3.0-or-later
//! Kitty adapter: interactive terminal, never closed automatically.

use super::{Adapter, AdapterCapabilities, ComponentKind};

pub struct KittyAdapter;

impl Adapter for KittyAdapter {
    fn name(&self) -> &'static str {
        "kitty"
    }

    fn display_name(&self) -> &'static str {
        "Kitty"
    }

    fn dotfile_target(&self) -> Option<&'static str> {
        Some("kitty")
    }

    fn kind(&self) -> ComponentKind {
        ComponentKind::Interactive
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            status_check: true,
            ..Default::default()
        }
    }
}
