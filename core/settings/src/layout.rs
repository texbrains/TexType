//! Where a window's modules are: on each edge of the window the modules packed from its start and from its end, and
//! the modules the user removed. The ids and every window's default layout belong to the window (ui/editor's module
//! layer); this only keeps them, so an id the window no longer knows is dropped there, not here.

use serde::{Deserialize, Serialize};

/// One window's layout; a window without one has its default layout.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowLayout {
    pub top: EdgeModules,
    pub bottom: EdgeModules,
    pub left: EdgeModules,
    pub right: EdgeModules,
    pub removed: Vec<String>,
}

/// The modules on one edge: from its start (left or top) and from its end (right or bottom), in order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EdgeModules {
    pub start: Vec<String>,
    pub end: Vec<String>,
}
