//! Core storage types for MemPalace drawers.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drawer {
    pub id: String,
    pub content: String,
    pub wing: String,
    pub room: String,
    pub hall: String,
    pub source_file: Option<String>,
    pub date: Option<String>,
    pub importance: f32,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Default)]
pub struct DrawerFilter {
    pub wing: Option<String>,
    pub room: Option<String>,
    pub hall: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DrawerHit {
    pub drawer: Drawer,
    pub similarity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingStats {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomStats {
    pub name: String,
    pub wing: String,
    pub count: usize,
}
