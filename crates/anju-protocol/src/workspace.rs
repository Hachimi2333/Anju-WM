//! Virtual desktop (workspace) protocol models.

use serde::{Deserialize, Serialize};

/// Summary metadata for a single virtual desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub index: usize,
    pub name: String,
    pub window_count: usize,
    pub active: bool,
}

/// Complete workspace list and active workspace selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub active_index: usize,
    pub workspaces: Vec<WorkspaceInfo>,
}

impl Default for WorkspaceSnapshot {
    fn default() -> Self {
        Self::with_count(4)
    }
}

impl WorkspaceSnapshot {
    /// Creates a default snapshot with `count` numbered desktops, activating index 0.
    #[must_use]
    pub fn with_count(count: usize) -> Self {
        let count = count.max(1);
        let workspaces = (0..count)
            .map(|index| WorkspaceInfo {
                index,
                name: format!("Desktop {}", index + 1),
                window_count: 0,
                active: index == 0,
            })
            .collect();
        Self {
            active_index: 0,
            workspaces,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_snapshot_roundtrip() {
        let snapshot = WorkspaceSnapshot::with_count(4);
        assert_eq!(snapshot.workspaces.len(), 4);
        assert!(snapshot.workspaces[0].active);
        assert!(!snapshot.workspaces[1].active);

        let encoded = serde_json::to_string(&snapshot).expect("serialize workspace snapshot");
        let decoded: WorkspaceSnapshot =
            serde_json::from_str(&encoded).expect("deserialize workspace snapshot");
        assert_eq!(snapshot, decoded);
    }
}
