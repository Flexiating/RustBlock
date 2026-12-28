//! Reads the errors out of what GCC, Clang and Python print.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// As the compiler wrote it. Empty when the error has no place, as from the linker.
    pub file: String,
    /// From 1, or 0 when there is no place.
    pub line: usize,
    /// From 1, as the compiler counts them, or 0.
    pub column: usize,
    pub severity: Severity,
    pub message: String,
}

impl Diagnostic {
    /// Whether this is about `source`, which the compiler was given by its name alone.
    pub fn is_in(&self, source: &Path) -> bool {
        !self.file.is_empty() && Path::new(&self.file).file_name() == source.file_name()
    }
}

/// The errors and warnings in a compiler's output, in its order.
pub fn parse(output: &str) -> Vec<Diagnostic> {
    let mut found: Vec<Diagnostic> = Vec::new();
    for line in output.lines() {
        if let Some(diagnostic) = located(line).or_else(|| linker(line))
            && !found.contains(&diagnostic)
        {
            found.push(diagnostic);
        }
    }
    found
}

fn located(line: &str) -> Option<Diagnostic> {
    let marks = [
        (": fatal error: ", Severity::Error),
        (": error: ", Severity::Error),
        (": warning: ", Severity::Warning),
    ];
    let (at, mark, severity) = marks
        .iter()
        .filter_map(|(mark, s)| Some((line.find(mark)?, *mark, *s)))
        .min_by_key(|m| m.0)?;
    let message = line[at + mark.len()..].trim().to_string();
    // `file:line:column`, `file:line`, or the name of the tool. A Windows path has a `:` of its own.
    let place = &line[..at];
    let number = |text: &str| text.parse::<usize>().ok();
    let (file, line, column) = match place.rsplit_once(':') {
        Some((rest, last)) if number(last).is_some() => {
            let last = number(last)?;
            match rest.rsplit_once(':') {
                Some((file, line)) if number(line).is_some() => (file, number(line)?, last),
                _ => (rest, last, 0),
            }
        }
        _ => ("", 0, 0),
    };
    Some(Diagnostic { file: file.into(), line, column, severity, message })
}

fn linker(line: &str) -> Option<Diagnostic> {
    // The one before the last is for arrays of more than 2 GB, the last for a program that runs.
    let marks = [
        "undefined reference to ",
        "multiple definition of ",
        "relocation truncated to fit",
        "cannot open output file ",
    ];
    let message = marks
        .iter()
        .find_map(|mark| line.find(mark).map(|at| line[at..].to_string()))
        // Apple's linker names what is missing on a line of its own.
        .or_else(|| {
            let name = line.trim().strip_suffix(", referenced from:")?;
            Some(format!("undefined symbol {name}"))
        })?;
    Some(Diagnostic { file: String::new(), line: 0, column: 0, severity: Severity::Error, message })
}

/// The error that ended a Python program, at the last place in `source`.
pub fn python(output: &str, source: &Path) -> Option<Diagnostic> {
    let start =
        output.rfind("Traceback (most recent call last):").or_else(|| output.rfind("  File \""))?;
    let mut place = None;
    let mut message = None;
    for line in output[start..].lines() {
        if let Some(rest) = line.trim_start().strip_prefix("File \"") {
            let (file, rest) = rest.split_once("\", line ")?;
            let digits = rest.split(|c: char| !c.is_ascii_digit()).next()?;
            if Path::new(file).file_name() == source.file_name() {
                place = Some((file.to_string(), digits.parse().ok()?));
            }
        } else if place.is_some()
            && !line.starts_with(' ')
            && line.split([':', ' ']).next().is_some_and(|name| {
                name.ends_with("Error")
                    || name.ends_with("Exception")
                    || name.ends_with("Interrupt")
            })
        {
            message = Some(line.trim().to_string());
            break;
        }
    }
    let (file, line) = place?;
    Some(Diagnostic { file, line, column: 0, severity: Severity::Error, message: message? })
}

/// Where the compiler's `column` is in `line`, in bytes.
///
/// Clang counts bytes. GCC counts what is seen, with a tab reaching the next multiple of 8.
pub fn column_to_byte(line: &str, column: usize, gcc: bool) -> usize {
    let wanted = column.saturating_sub(1);
    if !gcc {
        return (0..=wanted.min(line.len())).rev().find(|&i| line.is_char_boundary(i)).unwrap_or(0);
    }
    let mut seen = 0;
    for (at, c) in line.char_indices() {
        if seen >= wanted {
            return at;
        }
        seen += if c == '\t' { 8 - seen % 8 } else { 1 };
    }
    line.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcc_on_windows_and_clang() {
        let output = "In file included from C:\\a b\\x.cpp:1:\n\
            C:\\a b\\x.cpp: In function 'int main()':\n\
            C:\\a b\\x.cpp:12:7: error: expected ';' before 'b'\n\
            bài 1.cpp:3:1: warning: unused variable 'a' [-Wunused-variable]\n\
            bài 1.cpp:3:1: note: here\n\
            x.cpp:1:10: fatal error: 'ext/pb_ds/a.hpp' file not found\n\
            clang: error: linker command failed with exit code 1 (use -v to see invocation)\n";
        let found = parse(output);
        assert_eq!(found.len(), 4);
        assert_eq!(
            (found[0].file.as_str(), found[0].line, found[0].column),
            ("C:\\a b\\x.cpp", 12, 7)
        );
        assert_eq!(found[0].message, "expected ';' before 'b'");
        assert_eq!(found[1].severity, Severity::Warning);
        assert!(found[1].is_in(Path::new("/home/bài 1.cpp")));
        assert_eq!(found[2].line, 1);
        assert_eq!(found[3].line, 0);
    }

    #[test]
    fn linker_errors() {
        let found = parse(
            "/usr/bin/ld: /tmp/cc1.o: in function `main':\nx.cpp:(.text+0x5): undefined reference to `f()'\n",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].message, "undefined reference to `f()'");
        let found = parse(
            "Undefined symbols for architecture arm64:\n  \"f()\", referenced from:\n      _main in x.o\n",
        );
        assert_eq!(found[0].message, "undefined symbol \"f()\"");
        let found = parse(
            "ld.exe: cannot open output file bai.exe: Permission denied\nx.o:x.cpp:(.text+0x7): relocation truncated to fit: R_X86_64_PC32 against `.bss'\n",
        );
        assert_eq!(found[0].message, "cannot open output file bai.exe: Permission denied");
        assert!(found[1].message.starts_with("relocation truncated to fit"));
    }

    #[test]
    fn python_errors() {
        let source = Path::new("/a b/x.py");
        let output = "hi\nTraceback (most recent call last):\n  File \"/a b/x.py\", line 9, in <module>\n    f()\n  \
            File \"/a b/x.py\", line 4, in f\n    int('a')\n    ~~~^^^^^\n  File \"/lib/y.py\", line 100, in g\n    z\n\
            ValueError: invalid literal\n";
        let found = python(output, source).unwrap();
        assert_eq!((found.line, found.message.as_str()), (4, "ValueError: invalid literal"));
        let output =
            "  File \"/a b/x.py\", line 2\n    if x\n        ^\nSyntaxError: expected ':'\n";
        assert_eq!(python(output, source).unwrap().line, 2);
        assert_eq!(python("all good\n", source), None);
    }

    #[test]
    fn columns() {
        assert_eq!(column_to_byte("\tab", 9, true), 1);
        assert_eq!(column_to_byte("ếa", 2, true), 3);
        assert_eq!(column_to_byte("ếa", 4, false), 3);
        assert_eq!(column_to_byte("ếa", 2, false), 0);
        assert_eq!(column_to_byte("a", 99, true), 1);
        assert_eq!(column_to_byte("a", 0, false), 0);
    }
}
