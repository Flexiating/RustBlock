//! What the window looked like, and the files that were open lately.

use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// The last one first.
    pub recent: Vec<PathBuf>,
    pub management: bool,
    pub management_width: f64,
    pub logs: bool,
    pub logs_height: f64,
    pub tests: bool,
    pub tests_width: f64,
    pub watches_width: f64,
    /// The note about debugging in Code::Blocks was shown.
    pub told_project: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            management: true,
            management_width: 200.0,
            logs: true,
            logs_height: 200.0,
            tests: true,
            tests_width: 264.0,
            watches_width: 330.0,
            told_project: false,
        }
    }
}

impl Window {
    pub const MANAGEMENT_WIDTH: RangeInclusive<f64> = 144.0..=480.0;
    pub const LOGS_HEIGHT: RangeInclusive<f64> = 96.0..=640.0;
    pub const TESTS_WIDTH: RangeInclusive<f64> = 248.0..=640.0;
    const RECENT: usize = 10;

    /// What was kept, or the defaults: nothing here is worth a message.
    pub fn load(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut window: Self = serde_json::from_str(&text).unwrap_or_default();
        let fit = |size: &mut f64, limits: RangeInclusive<f64>| {
            *size = size.clamp(*limits.start(), *limits.end());
        };
        fit(&mut window.management_width, Self::MANAGEMENT_WIDTH);
        fit(&mut window.logs_height, Self::LOGS_HEIGHT);
        fit(&mut window.tests_width, Self::TESTS_WIDTH);
        fit(&mut window.watches_width, Self::TESTS_WIDTH);
        window
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::files::write_atomic(path, &serde_json::to_vec(self)?)
    }

    pub fn opened(&mut self, path: PathBuf) {
        self.recent.retain(|old| *old != path);
        self.recent.insert(0, path);
        self.recent.truncate(Self::RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_back_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data/window.json");
        assert_eq!(Window::load(&path), Window::default());
        let mut window = Window { management: false, logs_height: 300.0, ..Window::default() };
        window.opened("a.cpp".into());
        window.save(&path).unwrap();
        assert_eq!(Window::load(&path), window);
    }

    #[test]
    fn a_damaged_or_older_file_is_no_reason_to_stop() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("window.json");
        std::fs::write(&path, "{\"logs\": fal").unwrap();
        assert_eq!(Window::load(&path), Window::default());
        std::fs::write(&path, "{\"tests\": false, \"logs_height\": -5, \"tests_width\": 1e300}")
            .unwrap();
        let window = Window::load(&path);
        assert!(!window.tests && window.management);
        assert_eq!(window.logs_height, *Window::LOGS_HEIGHT.start());
        assert_eq!(window.tests_width, *Window::TESTS_WIDTH.end());
    }

    #[test]
    fn keeps_the_last_ten_files_once_each() {
        let mut window = Window::default();
        for i in 0..12 {
            window.opened(format!("{i}.cpp").into());
        }
        window.opened("5.cpp".into());
        let names: Vec<_> = window.recent.iter().map(|p| p.to_str().unwrap()).collect();
        assert_eq!(
            names,
            ["5", "11", "10", "9", "8", "7", "6", "4", "3", "2"].map(|n| format!("{n}.cpp"))
        );
    }
}
