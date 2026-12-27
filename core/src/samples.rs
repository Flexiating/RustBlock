//! Sample tests: inputs with the answers they should give, kept beside the code.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::compile::Stopper;
use crate::process;
use crate::run::{Crash, Task};

/// More output than this is no answer. Without a limit, an endless loop fills the memory.
const MAX_OUTPUT: usize = 32 << 20;
const MAX_ERRORS: usize = 16 << 10;

/// Starting a program and a busy computer take time that is not the program's fault.
const SLACK: Duration = Duration::from_millis(500);
/// A Mac checks each new program when it runs for the first time.
const FIRST_RUN: Duration = Duration::from_secs(if cfg!(target_os = "macos") { 3 } else { 0 });

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sample {
    pub input: String,
    /// Empty when nobody knows it: the program then only runs.
    pub answer: String,
}

/// The files a program reads and writes instead of using the keyboard and the screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileNames {
    pub input: String,
    pub output: String,
}

impl FileNames {
    /// `BAI1.INP` and `BAI1.OUT` for `bai1.cpp`.
    pub fn of(source: &Path) -> Self {
        let name = source.file_stem().unwrap_or(OsStr::new("bai1")).to_string_lossy();
        let name = name.to_uppercase();
        Self { input: format!("{name}.INP"), output: format!("{name}.OUT") }
    }

    /// Only names inside the test's own folder. A path could lead to the student's files.
    pub fn are_valid(&self) -> bool {
        let valid = |name: &str| {
            !name.is_empty()
                && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'])
                && !name.chars().all(|c| c == '.' || c == ' ')
        };
        valid(&self.input) && valid(&self.output) && self.input != self.output
    }
}

/// What the file with the tests of one program holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Samples {
    pub tests: Vec<Sample>,
    /// Whether the program uses files. The names stay when that is switched off.
    pub use_files: bool,
    pub names: Option<FileNames>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stress: Option<Partners>,
}

/// The other two programs of a stress test, see [`crate::stress`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Partners {
    pub generator: Option<PathBuf>,
    /// A slow program whose answers are right.
    pub brute: Option<PathBuf>,
    pub tests: u32,
}

/// `.rustblock/bai1.cpp.json` for `bai1.cpp`.
pub fn path(source: &Path) -> Option<PathBuf> {
    let mut name = source.file_name()?.to_os_string();
    name.push(".json");
    Some(source.parent()?.join(".rustblock").join(name))
}

impl Samples {
    /// The tests of `source`. A file that can't be read is set aside, never overwritten.
    pub fn load(source: &Path) -> Self {
        let Some(path) = path(source) else { return Self::default() };
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&path, path.with_extension("broken.json"));
            Self::default()
        })
    }

    pub fn save(&self, source: &Path) -> io::Result<()> {
        let path = path(source).ok_or(io::ErrorKind::InvalidInput)?;
        if *self == Self::default() && !path.exists() {
            return Ok(());
        }
        crate::files::write_atomic(&path, &serde_json::to_vec_pretty(self)?)
    }
}

/// A new folder that is gone with the last use of this.
#[derive(Debug)]
pub struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    pub fn new(cache: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent = cache.join("tests");
        std::fs::create_dir_all(&parent)?;
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let folder = parent.join(format!("{}-{number}", std::process::id()));
            match std::fs::create_dir(&folder) {
                Ok(()) => return Ok(Self(folder)),
                // From an earlier process with the same number, that did not end well.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        // On Windows, a program that was just stopped can hold its files a little longer.
        for _ in 0..20 {
            match std::fs::remove_dir_all(&self.0) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => return,
            }
        }
    }
}

/// Removes the folders of tests that a crash of RustBlock left behind.
pub fn forget_old_folders(cache: &Path) {
    let day = Duration::from_secs(24 * 60 * 60);
    for folder in std::fs::read_dir(cache.join("tests")).into_iter().flatten().flatten() {
        let age = folder.metadata().and_then(|data| data.modified()).ok();
        if age.and_then(|time| time.elapsed().ok()).is_some_and(|age| age > day) {
            let _ = std::fs::remove_dir_all(folder.path());
        }
    }
}

/// The first word that is not as it should be. Words count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub word: usize,
    /// `None` when the answer is shorter than the output, or the other way round.
    pub wanted: Option<String>,
    pub found: Option<String>,
}

/// Compares word by word, like the site's `tokens` checker. `None` when both are the same.
pub fn difference(answer: &str, output: &str) -> Option<Difference> {
    let (mut wanted, mut found) =
        (answer.split_ascii_whitespace(), output.split_ascii_whitespace());
    let mut word = 0;
    loop {
        word += 1;
        match (wanted.next(), found.next()) {
            (None, None) => return None,
            (a, b) if a == b => {}
            (a, b) => {
                let short = |text: &str| text.chars().take(80).collect();
                return Some(Difference { word, wanted: a.map(short), found: b.map(short) });
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Wrong(Difference),
    /// It ran, and there is no answer to compare with.
    Ran,
    /// The program did not write the file of this name.
    NoFile(String),
    TooSlow,
    Crashed(Crash),
    /// It ended with a code that is not 0, which a judge takes as a crash.
    BadExit(u32),
    TooMuchOutput,
    Stopped,
    /// It could not be started.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub verdict: Verdict,
    /// Processor time, which other programs and the start on a Mac do not change.
    pub took: Duration,
    /// What it printed, or wrote into its file.
    pub output: String,
    pub errors: String,
}

/// Puts the input where the program finds it.
pub fn lay_out(folder: &Path, sample: &Sample, names: Option<&FileNames>) -> io::Result<()> {
    if let Some(names) = names {
        std::fs::write(folder.join(&names.input), with_line_end(&sample.input))?;
    }
    Ok(())
}

/// Some ways of reading lines miss a last line that does not end.
pub fn with_line_end(input: &str) -> String {
    let end = if input.is_empty() || input.ends_with('\n') { "" } else { "\n" };
    format!("{input}{end}")
}

/// Runs `task` on `sample` in a folder of its own, and waits for it. `first` is the first run after
/// compiling.
pub fn run(
    task: &Task,
    sample: &Sample,
    names: Option<&FileNames>,
    limit: Duration,
    first: bool,
    cache: &Path,
    stopper: &Stopper,
) -> Outcome {
    let way = match names {
        None => Way { file: None, typed: true, outputs: &[], must_write: false },
        Some(names) => Way {
            file: Some(&names.input),
            typed: false,
            outputs: std::slice::from_ref(&names.output),
            must_write: true,
        },
    };
    run_in_way(task, sample, &way, limit, first, cache, stopper)
}

/// How a program gets its input, and where its output is.
pub(crate) struct Way<'a> {
    /// Its input is in the file of this name.
    pub file: Option<&'a str>,
    /// Its input is typed.
    pub typed: bool,
    /// The first of these files that is there afterwards is its output.
    pub outputs: &'a [String],
    /// Else what it printed counts when none of them is there.
    pub must_write: bool,
}

pub(crate) fn run_in_way(
    task: &Task,
    sample: &Sample,
    way: &Way,
    limit: Duration,
    first: bool,
    cache: &Path,
    stopper: &Stopper,
) -> Outcome {
    try_run(task, sample, way, limit, first, cache, stopper).unwrap_or_else(|error| {
        let stopped = error.kind() == io::ErrorKind::Interrupted;
        Outcome {
            verdict: if stopped { Verdict::Stopped } else { Verdict::Failed(error.to_string()) },
            took: Duration::ZERO,
            output: String::new(),
            errors: String::new(),
        }
    })
}

fn try_run(
    task: &Task,
    sample: &Sample,
    way: &Way,
    limit: Duration,
    first: bool,
    cache: &Path,
    stopper: &Stopper,
) -> io::Result<Outcome> {
    let folder = TemporaryFolder::new(cache)?;
    // Not in the folder where the program runs: it could be a name that the program uses.
    let typed = TemporaryFolder::new(cache)?;
    if let Some(name) = way.file {
        std::fs::write(folder.path().join(name), with_line_end(&sample.input))?;
    }
    let input = typed.path().join("input");
    let text = if way.typed { with_line_end(&sample.input) } else { String::new() };
    std::fs::write(&input, text)?;

    let mut command = process::command(&task.program);
    command
        .args(&task.arguments)
        .current_dir(folder.path())
        .stdin(std::fs::File::open(&input)?)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Python would use the computer's old character set when it writes into a pipe.
        .env("PYTHONIOENCODING", "utf-8")
        .env("NO_COLOR", "1");
    if let Some(libraries) = &task.libraries {
        command.env("PATH", process::path_with(libraries));
    }
    let mut child = stopper.start(|| command.spawn())?;
    let started = Instant::now();
    let printed = read_all(child.stdout.take(), MAX_OUTPUT);
    let errors = read_all(child.stderr.take(), MAX_ERRORS);

    let deadline = limit + SLACK + if first { FIRST_RUN } else { Duration::ZERO };
    let mut killed = None;
    let mut early: Option<(Vec<u8>, bool)> = None;
    let end = loop {
        if let Some(end) = End::of(&mut child)? {
            break end;
        }
        if killed.is_none() {
            if early.is_none() {
                early = printed.try_recv().ok();
            }
            let too_much = early.as_ref().is_some_and(|(_, cut)| *cut);
            if too_much || started.elapsed() > deadline {
                killed = Some(if too_much { Verdict::TooMuchOutput } else { Verdict::TooSlow });
                process::kill_tree(child.id());
            }
        }
        let waited = started.elapsed();
        std::thread::sleep(if waited < Duration::from_millis(50) {
            Duration::from_millis(1)
        } else {
            Duration::from_millis(5)
        });
    };
    // What it left behind would keep the output open.
    #[cfg(unix)]
    process::kill_tree(child.id());
    stopper.ended();
    if stopper.is_stopped() {
        return Err(io::ErrorKind::Interrupted.into());
    }

    let patience = Duration::from_secs(2);
    let (printed, cut) = early.or_else(|| printed.recv_timeout(patience).ok()).unwrap_or_default();
    let errors = errors.recv_timeout(patience).unwrap_or_default().0;
    let mut output = printed;
    let mut missing = None;
    let mut cut = cut;
    let mut files =
        way.outputs.iter().filter_map(|name| std::fs::File::open(folder.path().join(name)).ok());
    if let Some(file) = files.next() {
        output.clear();
        file.take(MAX_OUTPUT as u64 + 1).read_to_end(&mut output)?;
        cut = output.len() > MAX_OUTPUT;
        output.truncate(MAX_OUTPUT);
    } else if way.must_write {
        // What it printed instead stays, to see that it did not use the file.
        missing = way.outputs.first().cloned();
    }
    drop(files);
    let output = String::from_utf8_lossy(&output).into_owned();
    let verdict = if let Some(verdict) = killed {
        verdict
    } else if let Some(crash) = end.crash {
        Verdict::Crashed(crash)
    } else if end.took > limit {
        Verdict::TooSlow
    } else if end.code != 0 {
        Verdict::BadExit(end.code)
    } else if cut {
        Verdict::TooMuchOutput
    } else if let Some(name) = missing {
        Verdict::NoFile(name)
    } else if sample.answer.trim().is_empty() {
        Verdict::Ran
    } else {
        difference(&sample.answer, &output).map_or(Verdict::Passed, Verdict::Wrong)
    };
    // How long it would have taken, nobody knows.
    let took = if verdict == Verdict::TooSlow { limit } else { end.took };
    Ok(Outcome { verdict, took, output, errors: String::from_utf8_lossy(&errors).into_owned() })
}

/// Reads up to `most` bytes on another thread, and says whether there were more.
fn read_all(from: Option<impl Read + Send + 'static>, most: usize) -> Receiver<(Vec<u8>, bool)> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let Some(mut from) = from else { return };
        let mut all = Vec::new();
        let _ = from.by_ref().take(most as u64).read_to_end(&mut all);
        let more = all.len() == most && from.read(&mut [0]).is_ok_and(|n| n > 0);
        let _ = sender.send((all, more));
        // Or the program would wait for ever to print the rest.
        let _ = io::copy(&mut from, &mut io::sink());
    });
    receiver
}

/// How a program ended.
struct End {
    took: Duration,
    code: u32,
    crash: Option<Crash>,
}

impl End {
    /// `None` while it runs.
    #[cfg(unix)]
    fn of(child: &mut Child) -> io::Result<Option<Self>> {
        let (mut status, pid) = (0, child.id().cast_signed());
        // SAFETY: a zeroed `rusage` is valid, and wait4 fills it in.
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: both pointers are to variables that live here. `child` is not waited for elsewhere.
        match unsafe { libc::wait4(pid, &mut status, libc::WNOHANG, &mut usage) } {
            0 => return Ok(None),
            -1 => return Err(io::Error::last_os_error()),
            _ => {}
        }
        let time = |t: libc::timeval| {
            Duration::from_secs(t.tv_sec.cast_unsigned())
                + Duration::from_micros(t.tv_usec.try_into().unwrap_or(0))
        };
        let crash = libc::WIFSIGNALED(status).then(|| Crash::of_signal(libc::WTERMSIG(status)));
        let code = if crash.is_some() { 0 } else { libc::WEXITSTATUS(status).cast_unsigned() };
        Ok(Some(Self { took: time(usage.ru_utime) + time(usage.ru_stime), code, crash }))
    }

    #[cfg(windows)]
    fn of(child: &mut Child) -> io::Result<Option<Self>> {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetProcessTimes(
                process: *mut core::ffi::c_void,
                created: *mut u64,
                ended: *mut u64,
                kernel: *mut u64,
                user: *mut u64,
            ) -> i32;
        }
        let Some(status) = child.try_wait()? else { return Ok(None) };
        let (mut created, mut ended, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: the handle lives as long as `child`. A FILETIME has the size of a u64, and u64 is
        // aligned at least as strictly.
        unsafe {
            GetProcessTimes(
                child.as_raw_handle().cast(),
                &mut created,
                &mut ended,
                &mut kernel,
                &mut user,
            )
        };
        let code = status.code().unwrap_or(-1).cast_unsigned();
        // In steps of 100 nanoseconds.
        let took = Duration::from_nanos((kernel + user) * 100);
        Ok(Some(Self { took, code, crash: Crash::of_windows_code(code) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_words() {
        assert_eq!(difference("1 2\n3\n", "1  2 3"), None);
        assert_eq!(difference("1\r\n2\r\n", "1\n2\n"), None);
        let word = |n, a: Option<&str>, b: Option<&str>| {
            Some(Difference { word: n, wanted: a.map(Into::into), found: b.map(Into::into) })
        };
        assert_eq!(difference("1 2 3", "1 5 3"), word(2, Some("2"), Some("5")));
        assert_eq!(difference("1 2", "1"), word(2, Some("2"), None));
        assert_eq!(difference("", "x"), word(1, None, Some("x")));
    }

    #[test]
    fn names_of_files() {
        let names = FileNames::of(Path::new("/x/bai1.cpp"));
        assert_eq!((names.input.as_str(), names.output.as_str()), ("BAI1.INP", "BAI1.OUT"));
        assert!(names.are_valid());
        for bad in ["", "../a", "a/b", "C:x", "..", "BAI1.OUT"] {
            assert!(!FileNames { input: bad.into(), ..names.clone() }.are_valid(), "{bad}");
        }
    }

    #[test]
    fn stays_beside_the_code() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("bài 1.cpp");
        Samples::default().save(&source).unwrap();
        assert!(!folder.path().join(".rustblock").exists(), "nothing to keep, nothing written");
        let samples = Samples {
            tests: vec![Sample { input: "1\n".into(), answer: "số".into() }],
            use_files: true,
            names: Some(FileNames::of(&source)),
            stress: Some(Partners { tests: 7, ..Partners::default() }),
        };
        samples.save(&source).unwrap();
        assert_eq!(Samples::load(&source), samples);
        let kept = path(&source).unwrap();
        std::fs::write(&kept, "{").unwrap();
        assert_eq!(Samples::load(&source), Samples::default());
        assert!(kept.with_extension("broken.json").exists());
        Samples::default().save(&source).unwrap();
    }

    #[cfg(unix)]
    mod programs {
        use super::*;

        fn outcome(script: &str, sample: &Sample, names: Option<&FileNames>) -> Outcome {
            let cache = tempfile::tempdir().unwrap();
            let task = Task {
                program: "/bin/sh".into(),
                arguments: vec!["-c".into(), script.into()],
                folder: "/".into(),
                libraries: None,
            };
            let limit = Duration::from_millis(300);
            let outcome =
                run(&task, sample, names, limit, false, cache.path(), &Stopper::default());
            let left = std::fs::read_dir(cache.path().join("tests")).unwrap().count();
            assert_eq!(left, 0, "the folder is removed");
            outcome
        }

        fn sample(input: &str, answer: &str) -> Sample {
            Sample { input: input.into(), answer: answer.into() }
        }

        #[test]
        fn verdicts() {
            let of = |script, answer| outcome(script, &sample("4 5", answer), None).verdict;
            assert_eq!(of("read a b; echo $b $a", " 5 4\n"), Verdict::Passed);
            assert!(matches!(of("echo 4", "5"), Verdict::Wrong(d) if d.word == 1));
            assert_eq!(of("echo 4", " "), Verdict::Ran);
            assert_eq!(of("exit 3", ""), Verdict::BadExit(3));
            assert_eq!(of("kill -SEGV $$", ""), Verdict::Crashed(Crash::Memory));
            assert_eq!(of("while :; do :; done", ""), Verdict::TooSlow);
            assert_eq!(of("sleep 100", ""), Verdict::TooSlow);
            assert_eq!(of("yes", ""), Verdict::TooMuchOutput);
            // What it left behind does not hold up the test.
            assert_eq!(of("sleep 100 & echo 1", "1"), Verdict::Passed);
        }

        #[test]
        fn files_in_place_of_keyboard_and_screen() {
            let names = FileNames { input: "A.INP".into(), output: "A.OUT".into() };
            let of = |script| outcome(script, &sample("4", "4"), Some(&names));
            assert_eq!(of("cat A.INP > A.OUT; echo x").verdict, Verdict::Passed);
            let printed = of("cat A.INP");
            assert_eq!(printed.verdict, Verdict::NoFile("A.OUT".into()));
            assert_eq!(printed.output, "4\n");
        }

        #[test]
        fn can_be_stopped() {
            let cache = tempfile::tempdir().unwrap();
            let task = Task {
                program: "/bin/sleep".into(),
                arguments: vec!["100".into()],
                folder: "/".into(),
                libraries: None,
            };
            let stopper = Stopper::default();
            let other = stopper.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                other.stop();
            });
            let long = Duration::from_secs(60);
            let outcome = run(&task, &Sample::default(), None, long, false, cache.path(), &stopper);
            assert_eq!(outcome.verdict, Verdict::Stopped);
        }
    }
}
