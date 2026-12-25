//! What is kept of the graph editor between two starts.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Graph, link};

/// Where the nodes go by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Springs,
    Tree,
    Fixed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The drawing as in a link.
    graph: String,
    pub header: bool,
    pub layout: Layout,
}

impl Default for Kept {
    fn default() -> Self {
        Self { graph: String::new(), header: true, layout: Layout::default() }
    }
}

impl Kept {
    pub fn new(graph: &Graph, header: bool, layout: Layout) -> Self {
        Self { graph: link::encode(graph), header, layout }
    }

    /// Nothing when there is no drawing or it is damaged.
    pub fn graph(&self) -> Option<Graph> {
        link::read(&self.graph)
    }

    pub fn load(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::files::write_atomic(path, &serde_json::to_vec(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::super::MAX_EDGES;
    use super::*;

    #[test]
    fn the_largest_drawing_is_back() {
        let mut graph = Graph::default();
        while graph.add_node(1.0, 2.0).is_some() {}
        for at in 0..MAX_EDGES {
            let edge = graph.add_edge(at % 200, (at + 1) % 200).unwrap();
            graph.edges[edge].weight = Some("ệ".repeat(12));
        }
        assert!(Kept::new(&graph, true, Layout::Fixed).graph() == Some(graph));
    }

    #[test]
    fn a_drawing_is_back_and_a_damaged_one_is_none() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data/graph.json");
        assert_eq!(Kept::load(&path), Kept::default());
        assert!(Kept::default().graph().is_none());
        let mut graph = Graph::default();
        graph.add_node(3.0, 4.0);
        let kept = Kept::new(&graph, false, Layout::Fixed);
        kept.save(&path).unwrap();
        assert_eq!(Kept::load(&path), kept);
        assert_eq!(Kept::load(&path).graph(), Some(graph));
        for bad in ["", "{", r#"{"graph":"%%%"}"#, r#"{"graph":7}"#] {
            std::fs::write(&path, bad).unwrap();
            assert!(Kept::load(&path).graph().is_none(), "{bad}");
        }
    }
}
