//! Code that is put in ready made: what a new file starts with, the student's own templates, and
//! the abbreviations of Code::Blocks.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Language;
use crate::edit::INDENT;
use crate::editing::Indent;

/// What a new file is for, as long as it has no name that says so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileKind {
    #[default]
    Cpp,
    Header,
    Python,
}

impl FileKind {
    pub const ALL: [Self; 3] = [Self::Cpp, Self::Header, Self::Python];

    pub fn language(self) -> Language {
        match self {
            Self::Cpp | Self::Header => Language::Cpp,
            Self::Python => Language::Python,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Cpp => "cpp",
            Self::Header => "h",
            Self::Python => "py",
        }
    }
}

/// What new files of each kind start with. As in Code::Blocks, a C++ file is empty until the
/// student writes something here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefaultCode {
    pub cpp: String,
    pub header: String,
    pub python: String,
}

impl Default for DefaultCode {
    fn default() -> Self {
        Self { cpp: String::new(), header: "#pragma once\n\n".into(), python: String::new() }
    }
}

impl DefaultCode {
    pub fn of(&self, kind: FileKind) -> &String {
        match kind {
            FileKind::Cpp => &self.cpp,
            FileKind::Header => &self.header,
            FileKind::Python => &self.python,
        }
    }

    pub fn of_mut(&mut self, kind: FileKind) -> &mut String {
        match kind {
            FileKind::Cpp => &mut self.cpp,
            FileKind::Header => &mut self.header,
            FileKind::Python => &mut self.python,
        }
    }
}

/// A template or an abbreviation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snippet {
    pub name: String,
    pub kind: FileKind,
    pub text: String,
}

impl Snippet {
    fn new(name: &str, kind: FileKind, text: &str) -> Self {
        Self { name: name.into(), kind, text: text.into() }
    }
}

/// An empty program, for a file that has to have something in it.
pub const MAIN: &str = "\
#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    \n    return 0;
}
";

const FILES: &str = "\
#include <bits/stdc++.h>
using namespace std;

#define TASK \"BAI1\"

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    if (ifstream(TASK \".INP\")) {
        freopen(TASK \".INP\", \"r\", stdin);
        freopen(TASK \".OUT\", \"w\", stdout);
    }
    \n    return 0;
}
";

const MULTITEST: &str = "\
#include <bits/stdc++.h>
using namespace std;

void solve() {
    \n}

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    int t;
    cin >> t;
    while (t--) solve();
    return 0;
}
";

const PYTHON: &str = "\
import sys

input = sys.stdin.readline


def main():
    \n

main()
";

/// The templates that come with RustBlock. The student can change and delete them.
pub fn templates() -> Vec<Snippet> {
    vec![
        Snippet::new("main", FileKind::Cpp, MAIN),
        Snippet::new("main, .INP/.OUT", FileKind::Cpp, FILES),
        Snippet::new("main, multitest", FileKind::Cpp, MULTITEST),
        Snippet::new("main", FileKind::Python, PYTHON),
    ]
}

/// Those of Code::Blocks 20.03, and a few for Python.
pub fn abbreviations() -> Vec<Snippet> {
    let cpp = [
        ("if", "if (|)\n    ;"),
        ("ifb", "if (|)\n{\n    \n}"),
        ("ife", "if (|)\n{\n    \n}\nelse\n{\n    \n}"),
        ("ifei", "if (|)\n{\n    \n}\nelse if ()\n{\n    \n}\nelse\n{\n    \n}"),
        (
            "guard",
            "#ifndef $(Guard token)\n#define $(Guard token)\n\n|\n\n#endif // $(Guard token)\n",
        ),
        ("while", "while (|)\n    ;"),
        ("whileb", "while (|)\n{\n    \n}"),
        ("do", "do\n{\n    \n} while (|);"),
        ("switch", "switch (|)\n{\ncase :\n    break;\n\ndefault:\n    break;\n}\n"),
        ("for", "for (|; ; )\n    ;"),
        ("forb", "for (|; ; )\n{\n    \n}"),
        (
            "class",
            "class $(Class name)|\n{\npublic:\n    $(Class name)();\n    ~$(Class name)();\n\
             protected:\nprivate:\n};\n",
        ),
        ("struct", "struct |\n{\n    \n};\n"),
    ];
    let python = [
        ("def", "def |():\n    "),
        ("for", "for i in range(|):\n    "),
        ("while", "while |:\n    "),
        ("ife", "if |:\n    \nelse:\n    "),
        ("class", "class $(Class name):\n    def __init__(self|):\n        "),
    ];
    let all = |kind, list: &[(&str, &str)]| {
        list.iter().map(|(name, text)| Snippet::new(name, kind, text)).collect::<Vec<_>>()
    };
    [all(FileKind::Cpp, &cpp), all(FileKind::Python, &python)].concat()
}

/// Where the cursor goes in a new file: into the first line that holds nothing but indentation, or
/// to the end.
pub fn first_place(text: &str) -> usize {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let line_end = start + line.trim_end_matches('\n').len();
        if line_end > start && text[start..line_end].trim().is_empty() {
            return line_end;
        }
        start += line.len();
    }
    text.len()
}

/// The abbreviation that is the word at `at`, and where that word is.
pub fn at<'a>(
    all: &'a [Snippet],
    text: &str,
    at: usize,
    language: Language,
) -> Option<(Range<usize>, &'a Snippet)> {
    let part = |c: &char| c.is_alphanumeric() || *c == '_';
    let before: usize = text[..at].chars().rev().take_while(part).map(char::len_utf8).sum();
    let after: usize = text[at..].chars().take_while(part).map(char::len_utf8).sum();
    let word = at - before..at + after;
    let name = &text[word.clone()];
    let found = all
        .iter()
        .find(|one| !name.is_empty() && one.name == name && one.kind.language() == language)?;
    Some((word, found))
}

/// What the student is asked for: each `$(name)` of the text, once.
pub fn blanks(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once("$(") {
        let Some((name, after)) = after.split_once(')') else { break };
        if !name.is_empty() && !all.iter().any(|other| other == name) {
            all.push(name.into());
        }
        rest = after;
    }
    all
}

/// The code of an abbreviation for a line that starts with `indent`, and where the cursor goes: to
/// the first `|`, or to the end. The steps of the text are four spaces wide, and become `step`. `values` are what was put in for the [`blanks`].
pub fn expand(
    text: &str,
    indent: &str,
    step: Indent,
    values: &[(String, String)],
) -> (String, usize) {
    // The bar is looked for first, so that one in a value stays.
    let (before, after) = text.split_once('|').unwrap_or((text, ""));
    let fill = |part: &str| {
        let mut part = part.to_string();
        part = part.replace(INDENT, &step.after(indent));
        part = part.replace('\n', &format!("\n{indent}"));
        values.iter().fold(part, |part, (name, value)| part.replace(&format!("$({name})"), value))
    };
    let (before, after) = (fill(before), fill(after));
    let at = before.len();
    (before + &after, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOUR: Indent = Indent { size: 4, tabs: false };

    #[test]
    fn a_new_file_starts_where_the_code_goes() {
        for one in templates() {
            let at = first_place(&one.text);
            assert!(one.text[..at].ends_with("\n    "), "{}", one.name);
            assert!(one.text[at..].starts_with('\n'), "{}", one.name);
        }
        assert_eq!(first_place(""), 0);
        assert_eq!(first_place("#pragma once\n\n"), 14);
        assert_eq!(first_place("a\n\t\nb"), 3);
    }

    #[test]
    fn finds_the_abbreviation_at_the_cursor() {
        let all = abbreviations();
        let name = |text: &str, place, language| {
            at(&all, text, place, language).map(|(range, one)| (range, one.text.lines().next()))
        };
        let cpp = name("  forb", 6, Language::Cpp).unwrap();
        assert_eq!(cpp, (2..6, Some("for (|; ; )")));
        // Also from the middle of the word.
        assert_eq!(name("  forb", 3, Language::Cpp).unwrap().0, 2..6);
        assert_eq!(name("for", 3, Language::Python).unwrap().1, Some("for i in range(|):"));
        assert!(name("forb", 4, Language::Python).is_none());
        assert!(name("a ", 2, Language::Cpp).is_none());
        assert!(name("", 0, Language::Cpp).is_none());
    }

    #[test]
    fn expands_with_the_indentation_and_the_values() {
        assert_eq!(
            expand("for (|; ; )\n    ;", "  ", FOUR, &[]),
            ("for (; ; )\n      ;".into(), 5)
        );
        assert_eq!(expand("do\n    x", "\t", FOUR, &[]), ("do\n\t\tx".into(), 6));
        let class = abbreviations().into_iter().find(|one| one.name == "class").unwrap().text;
        assert_eq!(blanks(&class), ["Class name"]);
        let (text, at) = expand(&class, "", FOUR, &[("Class name".into(), "A|B".into())]);
        assert!(text.starts_with("class A|B\n{\npublic:\n    A|B();\n    ~A|B();\nprotected:"));
        assert_eq!(at, "class A|B".len());
        assert!(blanks("$() $(x").is_empty());
    }
}
