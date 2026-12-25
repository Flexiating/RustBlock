//! Opening a file by typing part of its name.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::files;

const MAX_FILES: usize = 10_000;
const MAX_FOLDERS: usize = 2_000;

/// The files in `root` and the folders in it, nearest first. Reads the disk, so not for the
/// window's thread.
pub fn walk(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = VecDeque::from([root.to_path_buf()]);
    let mut opened = 0;
    while let Some(folder) = folders.pop_front() {
        opened += 1;
        for entry in files::list(&folder).unwrap_or_default() {
            // A link could lead back to a folder above.
            if entry.folder && !entry.path.is_symlink() {
                folders.push_back(entry.path);
            } else if !entry.folder {
                found.push(entry.path);
            }
        }
        if opened >= MAX_FOLDERS || found.len() >= MAX_FILES {
            break;
        }
    }
    found.truncate(MAX_FILES);
    found
}

/// The files that fit `typed`, the best first.
pub fn filter<'a>(files: &'a [PathBuf], root: &Path, typed: &str, most: usize) -> Vec<&'a PathBuf> {
    let typed: Vec<char> = typed
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .filter_map(plain)
        .collect();
    let mut scored: Vec<(i32, usize, &PathBuf)> = files
        .iter()
        .enumerate()
        .filter_map(|(order, path)| {
            let shown = path.strip_prefix(root).unwrap_or(path).to_string_lossy().to_lowercase();
            Some((score(&shown, &typed)?, order, path))
        })
        .collect();
    scored.sort_by_key(|(score, order, _)| (-score, *order));
    scored.into_iter().take(most).map(|(_, _, path)| path).collect()
}

/// How well the letters of `typed` fit, in order. Whole pieces, word starts and the name count most.
/// The letter without its accents, so that `bai` finds `bài`. Mac may keep an accent as a character
/// of its own, which gives nothing.
fn plain(letter: char) -> Option<char> {
    const GROUPS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    if matches!(letter, '\u{300}'..='\u{36f}') {
        return None;
    }
    let group = GROUPS.iter().find(|(_, accented)| accented.contains(letter));
    Some(group.map_or(letter, |(base, _)| *base))
}

fn score(path: &str, typed: &[char]) -> Option<i32> {
    let letters: Vec<char> = path.chars().filter_map(plain).collect();
    let name = letters.iter().rposition(|c| matches!(c, '/' | '\\')).map_or(0, |at| at + 1);
    // In the name alone if it fits there, else in the whole path.
    let from = |start: usize, bonus: i32| {
        let mut total = bonus - i32::try_from(letters.len()).unwrap_or(i32::MAX / 2) / 8;
        let mut at = start;
        let mut last = None;
        for wanted in typed {
            let found = at + letters[at..].iter().position(|c| c == wanted)?;
            let starts_word = found == start || !letters[found - 1].is_alphanumeric();
            total += 1;
            if found.checked_sub(1).is_some_and(|before| last == Some(before)) {
                total += 6;
            }
            if starts_word {
                total += 5;
            }
            last = Some(found);
            at = found + 1;
        }
        Some(total)
    };
    from(name, 20).or_else(|| from(0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_name_comes_first() {
        let root = Path::new("r");
        let files: Vec<PathBuf> =
            ["r/dfs/x.cpp", "r/dsu_fast.cpp", "r/dfs.cpp", "r/bài tập.cpp"].map(Into::into).into();
        let names = |typed| {
            filter(&files, root, typed, 9)
                .into_iter()
                .map(|p| p.to_str().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("dfs"), ["r/dfs.cpp", "r/dsu_fast.cpp", "r/dfs/x.cpp"]);
        assert_eq!(names("BÀI T"), ["r/bài tập.cpp"]);
        assert_eq!(names("bai tap"), ["r/bài tập.cpp"]);
        assert_eq!(names("zz"), [""; 0]);
        assert_eq!(names("").len(), 4);
    }

    #[test]
    fn walks_without_clutter() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("a/b")).unwrap();
        std::fs::create_dir_all(root.path().join(".git")).unwrap();
        for name in ["a/b/x.cpp", ".git/config", "y.py", "y.exe"] {
            std::fs::write(root.path().join(name), "").unwrap();
        }
        assert_eq!(walk(root.path()), [root.path().join("y.py"), root.path().join("a/b/x.cpp")]);
    }
}
