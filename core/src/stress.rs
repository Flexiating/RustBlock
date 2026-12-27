//! Stress testing: a generator makes random tests, and a slow program that is surely right says what
//! the answer is. It ends at the first test where the program that is checked says something else.
//!
//! The way of working, and the parts of the generator that a new one starts with, follow what VNOI
//! teaches: <https://wiki.vnoi.info/algo/skill/sinh-test-new>.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::Language;
use crate::compile::Stopper;
use crate::run::Task;
use crate::samples::{
    FileNames, Outcome, Partners, Sample, Verdict, Way, difference, run, run_in_way,
};

/// The generator and the slow program get this long for one test.
pub const PATIENCE: Duration = Duration::from_secs(10);

pub const TESTS: std::ops::RangeInclusive<u32> = 1..=100_000;
pub const USUAL_TESTS: u32 = 100;

/// So many equal tests after another, and the generator surely does not use its number.
const SAME: u32 = 5;

pub struct Programs {
    pub generator: Task,
    pub brute: Task,
    pub checked: Task,
}

/// How a stress test ended. Tests count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The outputs were the same on this many tests.
    AllSame(u32),
    /// The program that is checked did not pass this test.
    Bad {
        test: u32,
        sample: Sample,
        outcome: Outcome,
    },
    /// The generator did not work.
    Generator {
        test: u32,
        outcome: Outcome,
    },
    /// It makes the same test each time.
    NotRandom,
    /// The slow program did not work, or was too slow.
    Brute {
        test: u32,
        input: String,
        outcome: Outcome,
    },
    Stopped,
}

/// Blocks until done. `before` is told the number of each test before it runs. `names` are of the
/// files that the checked program uses, if it does.
pub fn check(
    programs: &Programs,
    names: Option<&FileNames>,
    tests: u32,
    limit: Duration,
    cache: &Path,
    stopper: &Stopper,
    mut before: impl FnMut(u32),
) -> Finding {
    let mut last = None;
    let mut same = 0;
    for test in 1..=tests {
        before(test);
        let first = test == 1;
        let made = generate(&programs.generator, names, test, cache, stopper);
        if made.verdict == Verdict::Stopped {
            return Finding::Stopped;
        }
        if made.verdict != Verdict::Ran {
            return Finding::Generator { test, outcome: made };
        }
        let input = made.output;
        same = if last.as_ref() == Some(&input) { same + 1 } else { 0 };
        if same + 1 >= SAME {
            return Finding::NotRandom;
        }
        last = Some(input.clone());

        let known = answer(&programs.brute, names, &input, first, cache, stopper);
        if known.verdict == Verdict::Stopped {
            return Finding::Stopped;
        }
        if known.verdict != Verdict::Ran {
            return Finding::Brute { test, input, outcome: known };
        }
        let sample = Sample { input, answer: known.output };
        let mut outcome = run(&programs.checked, &sample, names, limit, first, cache, stopper);
        // Here an empty answer is known, too.
        if outcome.verdict == Verdict::Ran {
            let wrong = difference(&sample.answer, &outcome.output);
            outcome.verdict = wrong.map_or(Verdict::Passed, Verdict::Wrong);
        }
        match outcome.verdict {
            Verdict::Stopped => return Finding::Stopped,
            Verdict::Passed => {}
            _ => return Finding::Bad { test, sample, outcome },
        }
    }
    Finding::AllSame(tests)
}

/// The generator gets the number of the test, and prints the test or writes the input file.
fn generate(
    task: &Task,
    names: Option<&FileNames>,
    test: u32,
    cache: &Path,
    stopper: &Stopper,
) -> Outcome {
    let mut task = task.clone();
    task.arguments.push(test.to_string().into());
    let files: Vec<String> = names.iter().map(|names| names.input.clone()).collect();
    let way = Way { file: None, typed: true, outputs: &files, must_write: false };
    // For those that read it.
    let number = Sample { input: test.to_string(), answer: String::new() };
    run_in_way(&task, &number, &way, PATIENCE, test == 1, cache, stopper)
}

/// The slow program may read and write as it likes, because it is often written in a hurry.
fn answer(
    task: &Task,
    names: Option<&FileNames>,
    input: &str,
    first: bool,
    cache: &Path,
    stopper: &Stopper,
) -> Outcome {
    let files: Vec<String> = names
        .iter()
        .flat_map(|names| {
            let stem = Path::new(&names.output).file_stem().unwrap_or_default().to_string_lossy();
            [format!("{stem}.ANS"), format!("{stem}.ans"), names.output.clone()]
        })
        .collect();
    let file = names.map(|names| names.input.as_str());
    let way = Way { file, typed: true, outputs: &files, must_write: false };
    let sample = Sample { input: input.into(), answer: String::new() };
    run_in_way(task, &sample, &way, PATIENCE, first, cache, stopper)
}

/// What a new generator starts with. `says` explains, in this order: the random number, where the
/// seed comes from, why `n` is small, and how a tree is made.
pub fn generator(says: [&str; 4]) -> String {
    let [random, seed, small, tree] = says;
    format!(
        "\
#include <bits/stdc++.h>
using namespace std;

mt19937_64 rng;

// {random}
long long rnd(long long l, long long r) {{
    return l + (long long)(rng() % (unsigned long long)(r - l + 1));
}}

int main(int argc, char* argv[]) {{
    // {seed}
    int test = argc > 1 ? atoi(argv[1]) : 1;
    rng.seed(7405 + test);

    // {small}
    int n = rnd(1, 10);
    cout << n << '\\n';
    for (int i = 1; i <= n; i++) cout << rnd(1, 20) << \" \\n\"[i == n];

    // {tree}
    // for (int i = 2; i <= n; i++) cout << rnd(1, i - 1) << ' ' << i << '\\n';
    return 0;
}}
"
    )
}

/// What the files of `source`'s generator and slow program are called when RustBlock makes them.
pub fn new_names(source: &Path) -> (PathBuf, PathBuf) {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    (
        source.with_file_name(format!("{stem}_gen.cpp")),
        source.with_file_name(format!("{stem}_trau.cpp")),
    )
}

/// The files beside `source` that look like its generator and its slow program. Reads the folder.
pub fn guess(source: &Path) -> Partners {
    let stem = |path: &Path| {
        path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace('â', "a")
    };
    let mine = stem(source);
    let all = std::fs::read_dir(source.parent().unwrap_or(Path::new("."))).into_iter().flatten();
    let mut all: Vec<PathBuf> = all
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != source && Language::of(path) != Language::Other)
        .collect();
    all.sort();
    let find = |words: &[&str]| {
        let fits = |path: &&PathBuf| words.iter().any(|word| stem(path).contains(word));
        // Those with the name of the problem, then those that serve every problem of the folder.
        let own = all.iter().filter(fits).find(|path| stem(path).contains(&mine));
        let whole = |path: &&PathBuf| words.contains(&stem(path).as_str());
        own.or_else(|| all.iter().find(whole)).cloned()
    };
    Partners {
        generator: find(&["gen", "generator", "sinh", "sinhtest", "sinh_test"]),
        brute: find(&["trau", "brute", "slow"]),
        tests: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_partners_by_their_names() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let path = folder.path().join(name);
            std::fs::write(&path, "").unwrap();
            path
        };
        let source = file("bai1.cpp");
        assert_eq!(guess(&source), Partners::default());
        let all = file("gen.cpp");
        file("bai2_trau.cpp");
        file("bai1_trau.txt");
        assert_eq!(guess(&source), Partners { generator: Some(all), ..Partners::default() });
        let (own, brute) = (file("bai1_gen.cpp"), file("Bai1_Trau.py"));
        let found = guess(&source);
        assert_eq!((found.generator, found.brute), (Some(own), Some(brute)));
    }

    #[cfg(unix)]
    mod programs {
        use super::*;

        fn script(text: &str) -> Task {
            Task {
                program: "/bin/sh".into(),
                // The number of the test is `$1`.
                arguments: vec!["-c".into(), text.into(), "sh".into()],
                folder: "/".into(),
                libraries: None,
            }
        }

        fn checked(
            generator: &str,
            brute: &str,
            checked: &str,
            names: Option<&FileNames>,
        ) -> Finding {
            let cache = tempfile::tempdir().unwrap();
            let programs = Programs {
                generator: script(generator),
                brute: script(brute),
                checked: script(checked),
            };
            let mut seen = 0;
            let limit = Duration::from_secs(1);
            let stopper = Stopper::default();
            check(&programs, names, 8, limit, cache.path(), &stopper, |test| {
                seen += 1;
                assert_eq!(test, seen);
            })
        }

        #[test]
        fn ends_at_the_first_test_that_differs() {
            let (make, right) = ("echo $1", "read n; echo $((n * 2))");
            assert_eq!(checked(make, right, right, None), Finding::AllSame(8));
            let wrong = "read n; if [ $n = 3 ]; then echo 7; else echo $((n * 2)); fi";
            let Finding::Bad { test, sample, outcome } = checked(make, right, wrong, None) else {
                panic!("not found");
            };
            assert_eq!((test, sample.input.as_str(), sample.answer.as_str()), (3, "3\n", "6\n"));
            assert!(matches!(outcome.verdict, Verdict::Wrong(_)));
            let crash = checked(make, right, "exit 1", None);
            assert!(matches!(crash, Finding::Bad { test: 1, .. }), "{crash:?}");
            let slow = checked(make, right, "sleep 9", None);
            assert!(matches!(slow, Finding::Bad { test: 1, .. }), "{slow:?}");
            // Saying nothing where the other one does is wrong too, and nothing twice is the same.
            assert!(matches!(checked(make, right, "true", None), Finding::Bad { .. }));
            assert!(matches!(checked(make, "true", right, None), Finding::Bad { .. }));
            assert_eq!(checked(make, "true", "true", None), Finding::AllSame(8));
        }

        #[test]
        fn says_which_program_does_not_work() {
            let right = "read n; echo $n";
            assert!(matches!(checked("exit 2", right, right, None), Finding::Generator { .. }));
            let broken = checked("echo $1", "exit 2", right, None);
            assert!(matches!(broken, Finding::Brute { test: 1, .. }));
            assert_eq!(checked("echo 5", right, right, None), Finding::NotRandom);
        }

        #[test]
        fn files_as_vnoi_calls_them() {
            let names = FileNames { input: "a.inp".into(), output: "a.out".into() };
            let make = "echo $1 > a.inp; echo made";
            let right = "cat a.inp > a.out";
            for brute in ["cat a.inp > a.ans", right, "cat"] {
                assert_eq!(checked(make, brute, right, Some(&names)), Finding::AllSame(8));
            }
            let printed = checked(make, right, "cat a.inp", Some(&names));
            assert!(matches!(
                printed,
                Finding::Bad { outcome: Outcome { verdict: Verdict::NoFile(_), .. }, .. }
            ));
        }

        #[test]
        fn the_new_generator_compiles_and_makes_other_tests() {
            let folder = tempfile::tempdir().unwrap();
            let (code, program) = (folder.path().join("g.cpp"), folder.path().join("g"));
            std::fs::write(&code, generator(["a", "b", "c", "d"])).unwrap();
            let mut command = std::process::Command::new("g++");
            assert!(
                command
                    .args(["-Wall", "-Werror", "-o"])
                    .args([&program, &code])
                    .status()
                    .unwrap()
                    .success()
            );
            let run = |test: &str| {
                std::process::Command::new(&program).arg(test).output().unwrap().stdout
            };
            assert_eq!(run("1"), run("1"));
            assert_ne!(run("1"), run("2"));
        }
    }
}
