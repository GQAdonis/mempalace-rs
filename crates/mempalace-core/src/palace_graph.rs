//! Palace graph — rooms as nodes, shared wings as edges, cross-wing rooms as tunnels.
//! Built from StorageBackend metadata at query time; no separate graph store.

use std::collections::{HashMap, HashSet, VecDeque};
use crate::storage::{StorageBackend, types::RoomStats};

/// A room node in the palace graph.
#[derive(Debug, Clone)]
pub struct RoomNode {
    pub wing: String,
    pub room: String,
    pub halls: Vec<String>,
    pub count: usize,
}

/// A tunnel — a room appearing in ≥2 wings, forming a cross-wing connection.
#[derive(Debug, Clone)]
pub struct Tunnel {
    pub room: String,
    pub wings: Vec<String>,
}

/// A BFS traversal result — a room reached at a given hop distance from the origin.
#[derive(Debug, Clone)]
pub struct TraversalNode {
    pub room: String,
    pub wing: String,
    pub hop: usize,
}

/// Aggregate statistics about the palace graph.
#[derive(Debug, Clone)]
pub struct GraphStats {
    pub total_wings: usize,
    pub total_rooms: usize,
    pub tunnel_rooms: usize,
    pub total_drawers: usize,
}

/// In-memory palace graph built from StorageBackend metadata.
pub struct PalaceGraph {
    /// All room-nodes: (wing, room) → RoomNode
    nodes: HashMap<(String, String), RoomNode>,
    /// room → deduplicated set of wings that contain it
    room_wings: HashMap<String, HashSet<String>>,
    /// Total drawer count across all nodes
    total_drawers: usize,
}

impl PalaceGraph {
    /// Build the graph by loading all room metadata from the storage backend.
    pub async fn build(backend: &dyn StorageBackend) -> anyhow::Result<Self> {
        let rooms: Vec<RoomStats> = backend.list_rooms(None).await?;

        let mut nodes: HashMap<(String, String), RoomNode> = HashMap::new();
        let mut room_wings: HashMap<String, HashSet<String>> = HashMap::new();
        let mut total_drawers = 0usize;

        for r in rooms {
            total_drawers += r.count;
            room_wings
                .entry(r.name.clone())
                .or_default()
                .insert(r.wing.clone());
            nodes.insert(
                (r.wing.clone(), r.name.clone()),
                RoomNode {
                    wing: r.wing,
                    room: r.name,
                    halls: Vec::new(), // halls populated lazily if needed
                    count: r.count,
                },
            );
        }

        Ok(Self { nodes, room_wings, total_drawers })
    }

    /// Return all tunnels — rooms that appear in ≥2 wings, sorted by room name.
    /// If `wing_a` and `wing_b` are provided, restrict to rooms that appear in both.
    pub fn find_tunnels(&self, wing_a: Option<&str>, wing_b: Option<&str>) -> Vec<Tunnel> {
        let mut tunnels: Vec<Tunnel> = self.room_wings
            .iter()
            .filter(|(_, wings)| wings.len() >= 2)
            .filter(|(_, wings)| {
                match (wing_a, wing_b) {
                    (Some(a), Some(b)) => wings.contains(a) && wings.contains(b),
                    (Some(a), None)    => wings.contains(a),
                    (None, Some(b))    => wings.contains(b),
                    (None, None)       => true,
                }
            })
            .map(|(room, wings)| {
                let mut sorted_wings: Vec<String> = wings.iter().cloned().collect();
                sorted_wings.sort();
                Tunnel { room: room.clone(), wings: sorted_wings }
            })
            .collect();
        tunnels.sort_by(|a, b| a.room.cmp(&b.room));
        tunnels
    }

    /// BFS traversal starting from `start_room`, up to `max_hops`.
    /// From any room, the next hop visits all rooms that share a wing with the current room.
    pub fn traverse(&self, start_room: &str, max_hops: usize) -> Vec<TraversalNode> {
        let mut results: Vec<TraversalNode> = Vec::new();
        let mut visited: HashSet<(String, String)> = HashSet::new();
        let mut queue: VecDeque<(String, String, usize)> = VecDeque::new(); // (wing, room, hop)

        // Seed BFS with all nodes for start_room across all wings
        for (wing, room) in self.nodes.keys() {
            if room == start_room {
                queue.push_back((wing.clone(), room.clone(), 0));
            }
        }

        while let Some((wing, room, hop)) = queue.pop_front() {
            if !visited.insert((wing.clone(), room.clone())) {
                continue;
            }
            results.push(TraversalNode { room: room.clone(), wing: wing.clone(), hop });

            if hop >= max_hops {
                continue;
            }

            // Find all rooms in the same wing
            for (next_wing, next_room) in self.nodes.keys() {
                if next_wing == &wing && !visited.contains(&(next_wing.clone(), next_room.clone())) {
                    queue.push_back((next_wing.clone(), next_room.clone(), hop + 1));
                }
            }
        }

        // Sort by hop, then wing, then room for deterministic output
        results.sort_by(|a, b| a.hop.cmp(&b.hop).then(a.wing.cmp(&b.wing)).then(a.room.cmp(&b.room)));
        results
    }

    /// Return aggregate statistics.
    pub fn stats(&self) -> GraphStats {
        let total_wings: HashSet<&str> = self.nodes.keys().map(|(w, _)| w.as_str()).collect();
        let tunnel_rooms = self.room_wings.values().filter(|wings| wings.len() >= 2).count();
        GraphStats {
            total_wings: total_wings.len(),
            total_rooms: self.room_wings.len(),
            tunnel_rooms,
            total_drawers: self.total_drawers,
        }
    }
}
