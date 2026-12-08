#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-network-manager2: network management.
//!
//! Real backends:
//! - [`network_manager`]: connection/device model plus a real WiFi scan
//!   over cfg80211 (`iw dev scan dump`).
//! - [`sigmanetwork`]: interface/connection model with DNS tracking.
//!
//! The CLI drives system tools (`ip`, `nmcli`, `iw`) for live state.

/// Connection/device model with real `iw`-based WiFi scanning.
pub mod network_manager;

/// SigmaNetwork interface/connection model.
pub mod sigmanetwork;

pub use network_manager::{
    Connection, ConnectionState, ConnectionType, NetworkDevice, NetworkManager,
};
pub use sigmanetwork::{NetworkConnection, NetworkInterface, SigmaNetwork};
