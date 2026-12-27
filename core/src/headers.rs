//! The libraries that fit after `#include <`.

use crate::complete::{Item, Sort, Suggestions};

/// Those of contests first, then the others of the standard library, with what they are for or the
/// version of C++ that has them.
const HEADERS: &[(&str, &str)] = &[
    ("bits/stdc++.h", "GCC"),
    ("iostream", "cin, cout"),
    ("algorithm", "sort, max, min"),
    ("vector", "vector"),
    ("string", "string"),
    ("cstdio", "scanf, printf"),
    ("cmath", "sqrt, pow"),
    ("cstring", "memset, strlen"),
    ("map", "map, multimap"),
    ("set", "set, multiset"),
    ("queue", "queue, priority_queue"),
    ("stack", "stack"),
    ("deque", "deque"),
    ("iomanip", "setprecision, setw"),
    ("fstream", "ifstream, ofstream"),
    ("sstream", "stringstream"),
    ("numeric", "accumulate, gcd, iota"),
    ("utility", "pair, swap"),
    ("tuple", "tuple, tie"),
    ("bitset", "bitset"),
    ("unordered_map", "unordered_map"),
    ("unordered_set", "unordered_set"),
    ("functional", "function, greater"),
    ("random", "mt19937"),
    ("chrono", "steady_clock"),
    ("climits", "INT_MAX, LLONG_MAX"),
    ("limits", "numeric_limits"),
    ("array", "array"),
    ("list", "list"),
    ("cstdlib", "abs, atoi, exit"),
    ("cassert", "assert"),
    ("cctype", "isdigit, tolower"),
    ("cstdint", "int64_t, uint32_t"),
    ("ctime", "clock, time"),
    ("ext/pb_ds/assoc_container.hpp", "GCC, tree"),
    ("ext/pb_ds/tree_policy.hpp", "GCC, tree"),
    ("ext/rope", "GCC, rope"),
    ("any", "C++17"),
    ("atomic", "atomic"),
    ("bit", "C++20"),
    ("cerrno", "errno"),
    ("cfloat", "DBL_MAX"),
    ("charconv", "C++17"),
    ("cinttypes", "PRId64"),
    ("compare", "C++20"),
    ("complex", "complex"),
    ("concepts", "C++20"),
    ("condition_variable", "condition_variable"),
    ("csignal", "signal"),
    ("cstdarg", "va_list"),
    ("cstddef", "size_t"),
    ("exception", "exception"),
    ("execution", "C++17"),
    ("filesystem", "C++17"),
    ("format", "C++20"),
    ("forward_list", "forward_list"),
    ("future", "async"),
    ("initializer_list", "initializer_list"),
    ("ios", "ios_base"),
    ("istream", "istream"),
    ("iterator", "back_inserter"),
    ("locale", "locale"),
    ("memory", "unique_ptr, shared_ptr"),
    ("mutex", "mutex"),
    ("new", "bad_alloc"),
    ("numbers", "C++20"),
    ("optional", "C++17"),
    ("ostream", "ostream, endl"),
    ("print", "C++23"),
    ("ranges", "C++20"),
    ("ratio", "ratio"),
    ("regex", "regex"),
    ("span", "C++20"),
    ("stdexcept", "runtime_error"),
    ("streambuf", "streambuf"),
    ("string_view", "C++17"),
    ("thread", "thread"),
    ("type_traits", "is_same"),
    ("typeinfo", "typeid"),
    ("valarray", "valarray"),
    ("variant", "C++17"),
    ("assert.h", "C"),
    ("ctype.h", "C"),
    ("limits.h", "C"),
    ("math.h", "C"),
    ("stdint.h", "C"),
    ("stdio.h", "C"),
    ("stdlib.h", "C"),
    ("string.h", "C"),
    ("time.h", "C"),
    ("conio.h", "Windows"),
    ("windows.h", "Windows"),
];

/// Where the name of a library starts, when `at` is in one: after `#include <` and before the `>`.
pub fn start(text: &str, at: usize) -> Option<usize> {
    let line = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    let rest = line.trim_start().strip_prefix('#')?.trim_start();
    let rest = rest.strip_prefix("include")?.trim_start().strip_prefix('<')?;
    (!rest.contains('>')).then_some(at - rest.len())
}

/// The libraries for a cursor at `at`, or `None` when it is not after `#include <`.
pub fn suggest(text: &str, at: usize) -> Option<Suggestions> {
    let start = start(text, at)?;
    let typed = text[start..at].trim_start().to_lowercase();
    // A part after a `/` or in the middle counts too, but later: `pb_ds` is what one remembers.
    let rank = |name: &str| match name.find(&typed) {
        Some(0) => Some(0),
        Some(_) if typed.len() > 1 => Some(1),
        _ => None,
    };
    let mut found: Vec<_> =
        HEADERS.iter().filter_map(|(name, about)| Some((rank(name)?, name, about))).collect();
    found.sort_by_key(|(rank, ..)| *rank);
    let items: Vec<Item> = found
        .into_iter()
        .map(|(_, name, about)| Item {
            name: (*name).into(),
            sort: Sort::Header,
            detail: (*about).into(),
            asks: false,
        })
        .collect();
    (!items.is_empty()).then_some(Suggestions { range: start..at, items, members: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        let found = suggest(text, text.len());
        found.map_or(Vec::new(), |found| found.items.into_iter().map(|item| item.name).collect())
    }

    #[test]
    fn after_the_bracket_all_and_then_those_that_fit() {
        assert_eq!(names("#include <")[0], "bits/stdc++.h");
        assert_eq!(names("int a;\n # include<vec"), ["vector"]);
        assert_eq!(names("#include <ALGO"), ["algorithm"]);
        assert_eq!(names("#include <s")[..3], ["string", "set", "stack"]);
        assert_eq!(names("#include <pb_ds").len(), 2);
        assert_eq!(names("#include <bits/std"), ["bits/stdc++.h"]);
        for none in ["#include <vector>", "#include \"a", "a < v", "// #include <v", "#include <zz"]
        {
            assert!(names(none).is_empty(), "{none}");
        }
    }

    #[test]
    fn replaces_what_was_typed() {
        let text = "#include <vec>\n";
        assert_eq!(suggest(text, 13).unwrap().range, 10..13);
    }

    #[test]
    fn each_library_is_there_once() {
        for (i, (name, _)) in HEADERS.iter().enumerate() {
            assert!(HEADERS[..i].iter().all(|(other, _)| other != name), "{name}");
        }
    }

    /// GCC knows them all, except for those of newer versions and of Windows.
    #[cfg(target_os = "linux")]
    #[test]
    fn they_exist() {
        let code: String = HEADERS
            .iter()
            .map(|(name, _)| format!("#if !__has_include(<{name}>)\nmissing {name}\n#endif\n"))
            .collect();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.cpp");
        std::fs::write(&file, code).unwrap();
        let out = std::process::Command::new("g++").args(["-E", "-P"]).arg(&file).output().unwrap();
        let missing = String::from_utf8_lossy(&out.stdout).into_owned();
        for line in missing.lines().filter(|line| line.starts_with("missing")) {
            let name = line.split_whitespace().last().unwrap();
            assert!(["conio.h", "windows.h", "print", "format"].contains(&name), "{name}");
        }
    }
}
