//! What a build and a program that ended say, in the words of Code::Blocks.

use std::time::Duration;

use crate::compile::Built;
use crate::diagnostics::Severity;
use crate::run::Ending;
use crate::settings::Logging;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Plain,
    Good,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub text: String,
    pub kind: Kind,
}

/// What a build says about the file `name`.
pub fn lines(built: &Built, name: &str, compiler: &str, logging: Logging) -> Vec<Line> {
    let mut all = Vec::new();
    let mut add = |text: String, kind| all.push(Line { text, kind });
    add(
        format!("-------------- Build file: {name} (compiler: {compiler}) --------------"),
        Kind::Plain,
    );
    let took = if built.reused { Duration::ZERO } else { built.took }.as_secs();
    let took = format!("({} minute(s), {} second(s))", took / 60, took % 60);
    let result = if built.program.is_some() { Kind::Good } else { Kind::Bad };
    if built.reused {
        add("Target is up to date.".into(), Kind::Plain);
    } else {
        let task = match logging {
            Logging::FullCommand => built.command.clone(),
            Logging::TaskDescription => format!("Compiling: {name}"),
        };
        add(task, Kind::Plain);
        for line in built.log.trim_end().lines() {
            let bad = line.contains(" error: ") || line.starts_with("error: ");
            add(line.into(), if bad { Kind::Bad } else { Kind::Plain });
        }
        let status = built.status.map_or_else(|| "?".into(), |status| status.to_string());
        add(format!("Process terminated with status {status} {took}"), result);
    }
    let count = |severity| built.diagnostics.iter().filter(|d| d.severity == severity).count();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    add(format!("{errors} error(s), {warnings} warning(s) {took}"), result);
    all
}

/// The last line of a program. `None` when it was stopped, because then it returned nothing.
pub fn returned(ending: Ending, took: Duration) -> Option<String> {
    let (Ending::Finished(code) | Ending::Crashed(_, code)) = ending else { return None };
    let seconds = took.as_secs_f64();
    // Windows gives its own errors as negative numbers.
    let number = code.cast_signed();
    Some(format!("Process returned {number} (0x{code:X})   execution time : {seconds:.3} s"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics;
    use crate::run::Crash;

    fn built(log: &str, status: i32) -> Built {
        Built {
            program: (status == 0).then(|| "p".into()),
            diagnostics: diagnostics::parse(log),
            log: log.into(),
            reused: false,
            command: "g++.exe -O2 a.cpp -o p".into(),
            status: Some(status),
            took: Duration::from_millis(1900),
        }
    }

    fn shown(built: &Built) -> Vec<(String, Kind)> {
        let all = lines(built, "a.cpp", "GNU GCC Compiler", Logging::FullCommand);
        all.into_iter().map(|l| (l.text, l.kind)).collect()
    }

    #[test]
    fn a_good_build() {
        assert_eq!(
            shown(&built("", 0)),
            [
                (
                    "-------------- Build file: a.cpp (compiler: GNU GCC Compiler) --------------",
                    Kind::Plain
                ),
                ("g++.exe -O2 a.cpp -o p", Kind::Plain),
                ("Process terminated with status 0 (0 minute(s), 1 second(s))", Kind::Good),
                ("0 error(s), 0 warning(s) (0 minute(s), 1 second(s))", Kind::Good),
            ]
            .map(|(text, kind)| (text.to_string(), kind))
        );
    }

    #[test]
    fn a_failed_build_shows_what_the_compiler_said() {
        let all = shown(&built(
            "a.cpp:1:21: error: 'x' was not declared\n    1 | x\na.cpp:2:1: warning: w\n",
            1,
        ));
        assert_eq!(all[2], ("a.cpp:1:21: error: 'x' was not declared".into(), Kind::Bad));
        assert_eq!(all[3].1, Kind::Plain);
        assert_eq!(
            all[5..],
            [
                (
                    "Process terminated with status 1 (0 minute(s), 1 second(s))".to_string(),
                    Kind::Bad
                ),
                ("1 error(s), 1 warning(s) (0 minute(s), 1 second(s))".to_string(), Kind::Bad),
            ]
        );
    }

    #[test]
    fn the_command_can_be_left_out() {
        let all = lines(&built("", 0), "a.cpp", "GCC", Logging::TaskDescription);
        assert_eq!(all[1].text, "Compiling: a.cpp");
    }

    #[test]
    fn nothing_to_do() {
        let mut same = built("", 0);
        same.reused = true;
        let all = shown(&same);
        assert_eq!(all.len(), 3);
        assert_eq!(all[1].0, "Target is up to date.");
        assert_eq!(all[2].0, "0 error(s), 0 warning(s) (0 minute(s), 0 second(s))");
    }

    #[test]
    fn how_a_program_ended() {
        let took = Duration::from_millis(12);
        let shown = |ending| returned(ending, took);
        assert_eq!(
            shown(Ending::Finished(0)).unwrap(),
            "Process returned 0 (0x0)   execution time : 0.012 s"
        );
        assert!(shown(Ending::Finished(255)).unwrap().contains("255 (0xFF)"));
        let crash = shown(Ending::Crashed(Crash::Memory, 0xC000_0005)).unwrap();
        assert!(crash.starts_with("Process returned -1073741819 (0xC0000005)"), "{crash}");
        assert_eq!(shown(Ending::Stopped), None);
    }
}
