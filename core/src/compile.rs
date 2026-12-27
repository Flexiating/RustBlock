//! Turns a C++ file into a program.

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::diagnostics::{self, Diagnostic};
use crate::process;
use crate::settings::{CompilerSettings, FLAGS, Standard, has_flag};
use crate::toolchain::{Compiler, Family};

/// What GCC's own `bits/stdc++.h` does, for compilers without one.
const ALL_HEADERS: &str = include_str!("../assets/stdcpp.h");

/// More than this of a compiler's output helps nobody, and a wrong template can print megabytes.
const MAX_LOG: usize = 256 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Mac,
    Linux,
}

impl System {
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };
}

/// What a debugged program needs before `main`, see the file itself.
const DEBUG_START: &str = include_str!("../assets/debug-start.cpp");

/// What `system` of a program does on a Mac, see the file itself.
const WINDOWS_COMMANDS: &str = include_str!("../assets/windows-commands.cpp");

/// Whether `code` calls `system`.
fn calls_system(code: &str) -> bool {
    code.match_indices("system").any(|(at, name)| {
        code[at + name.len()..].trim_start().starts_with('(')
            && !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
    })
}

/// The name that a debugged program's code has for the debugger. The real one can have letters that
/// an older GDB does not find.
pub const DEBUG_NAME: &str = "rustblock-code.cpp";

/// The arguments that build `source` into `output`. The settings page shows these same ones.
pub fn arguments(
    settings: &CompilerSettings,
    compiler: &Compiler,
    system: System,
    headers: &Path,
    source: &Path,
    output: &Path,
) -> Vec<OsString> {
    let mut all: Vec<OsString> = vec![standard_flag(settings.standard, compiler).into()];
    all.push(settings.optimisation.flag().into());
    for (on, flag) in
        [(settings.wall, "-Wall"), (settings.wextra, "-Wextra"), (settings.wshadow, "-Wshadow")]
    {
        if on {
            all.push(flag.into());
        }
    }
    let chosen = FLAGS.iter().map(|(flag, _)| *flag);
    let chosen = chosen.filter(|flag| settings.has(flag) && has_flag(system, flag));
    all.extend(chosen.map(OsString::from));
    if settings.max_errors > 0 {
        let flag = match compiler.family {
            Family::Gcc => "-fmax-errors",
            Family::Clang => "-ferror-limit",
        };
        all.push(format!("{flag}={}", settings.max_errors).into());
    }
    all.extend(settings.define_arguments());
    all.extend(settings.include_arguments());
    all.extend(settings.extra_arguments());
    match system {
        System::Windows => all.push(format!("-Wl,--stack,{}", settings.stack_bytes()).into()),
        System::Mac if compiler.family == Family::Clang => {
            all.push("-I".into());
            all.push(headers.into());
            all.push(format!("-Wl,-stack_size,{:#x}", settings.stack_bytes()).into());
            // Apple's processors go on after a division by zero, where the judge's stops.
            all.push("-fsanitize=integer-divide-by-zero".into());
            all.push("-fsanitize-trap=integer-divide-by-zero".into());
        }
        System::Mac => all.push(format!("-Wl,-stack_size,{:#x}", settings.stack_bytes()).into()),
        // Only for working on RustBlock itself: Linux sets the stack when a program starts.
        System::Linux => {}
    }
    // A name such as `-a.cpp` is a file, not an option.
    if source.as_os_str().as_encoded_bytes().starts_with(b"-") {
        all.push(Path::new(".").join(source).into());
    } else {
        all.push(source.into());
    }
    all.extend(settings.linker_arguments());
    all.push("-o".into());
    all.push(output.into());
    all
}

fn standard_flag(standard: Standard, compiler: &Compiler) -> &'static str {
    let gcc_before = |major| compiler.family == Family::Gcc && (1..major).contains(&compiler.major);
    match standard {
        // The names these versions had before they were finished.
        Standard::Cpp20 if gcc_before(10) => "-std=c++2a",
        Standard::Cpp23 if gcc_before(11) => "-std=c++2b",
        _ => standard.flag(),
    }
}

/// A command as a student would type it. Only to show: programs are started from the list itself.
pub fn display(program: &Path, arguments: &[OsString]) -> String {
    let all = std::iter::once(program.as_os_str()).chain(arguments.iter().map(OsString::as_os_str));
    let quoted = all.map(|a| {
        let text = a.to_string_lossy();
        if text.is_empty() || text.contains(char::is_whitespace) {
            format!("\"{text}\"")
        } else {
            text.into_owned()
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

/// Lets another thread stop a compiler that takes too long.
#[derive(Clone, Default)]
pub struct Stopper(Arc<Mutex<Stop>>);

#[derive(Default)]
struct Stop {
    pid: Option<u32>,
    stopped: bool,
}

impl Stopper {
    pub fn stop(&self) {
        let mut state = self.0.lock().unwrap();
        state.stopped = true;
        if let Some(pid) = state.pid.take() {
            process::kill_tree(pid);
        }
    }

    /// Starts a program that [`Self::stop`] then ends, unless it is too late for that.
    pub fn start(&self, start: impl FnOnce() -> io::Result<Child>) -> io::Result<Child> {
        let mut state = self.0.lock().unwrap();
        if state.stopped {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let child = start()?;
        state.pid = Some(child.id());
        Ok(child)
    }

    /// The program is gone: its number may now be given to another one.
    pub fn ended(&self) {
        self.0.lock().unwrap().pid = None;
    }

    pub fn is_stopped(&self) -> bool {
        self.0.lock().unwrap().stopped
    }
}

#[derive(Clone, Debug)]
pub struct Built {
    /// `None` when there were errors.
    pub program: Option<PathBuf>,
    pub diagnostics: Vec<Diagnostic>,
    /// Everything the compiler printed.
    pub log: String,
    /// Nothing had changed, so the compiler did not run.
    pub reused: bool,
    /// What was run, to show it. The compiler is without its folder.
    pub command: String,
    /// `None` when something else ended the compiler.
    pub status: Option<i32>,
    pub took: Duration,
}

/// Compiles the saved file `source`, unless the last program is still right. Blocks until done.
pub fn build(
    settings: &CompilerSettings,
    compiler: &Compiler,
    source: &Path,
    cache: &Path,
    stopper: &Stopper,
) -> io::Result<Built> {
    build_as(settings, compiler, source, cache, stopper, false)
}

/// Like [`build`], without optimisation and with what a debugger needs. Its code is called
/// [`DEBUG_NAME`].
pub fn build_for_debugger(
    settings: &CompilerSettings,
    compiler: &Compiler,
    source: &Path,
    cache: &Path,
    stopper: &Stopper,
) -> io::Result<Built> {
    build_as(settings, compiler, source, cache, stopper, true)
}

/// Where the program of `source` and what belongs to it are.
fn build_folder(source: &Path, cache: &Path) -> PathBuf {
    cache.join("build").join(format!("{:016x}", fnv(&[source.as_os_str().as_encoded_bytes()])))
}

const PROGRAM: &str = if cfg!(windows) { "program.exe" } else { "program" };

/// Whether `file` is a program, and not something that the student wrote.
fn is_program(file: &Path) -> bool {
    let mut start = [0; 4];
    let read = std::fs::File::open(file).and_then(|mut file| file.read_exact(&mut start));
    read.is_ok()
        && match System::CURRENT {
            System::Windows => start.starts_with(b"MZ"),
            System::Mac => start == [0xcf, 0xfa, 0xed, 0xfe] || start == [0xca, 0xfe, 0xba, 0xbe],
            System::Linux => start == *b"\x7fELF",
        }
}

/// Puts the `program` of `source` beside it, `bai.exe` for `bai.cpp`, as Code::Blocks does: a
/// generator of tests calls it from there. Never writes over what is not a program.
pub fn place_beside(source: &Path, program: &Path) -> io::Result<()> {
    let beside = source.with_extension(std::env::consts::EXE_EXTENSION);
    if beside == source {
        return Ok(());
    }
    if let Ok(there) = std::fs::symlink_metadata(&beside) {
        if !there.is_file() || !is_program(&beside) {
            let name = beside.file_name().unwrap_or_default().to_string_lossy();
            return Err(io::Error::other(format!("{name} is not a program, and stays")));
        }
        let new = std::fs::metadata(program)?;
        let fresh = there.modified().ok().zip(new.modified().ok()).is_some_and(|(a, b)| a >= b);
        if fresh && there.len() == new.len() {
            return Ok(());
        }
    }
    // Beside it first, so that no half of a program is ever there.
    let copy = beside.with_file_name(format!(".rustblock-{}.tmp", std::process::id()));
    let result = std::fs::copy(program, &copy).and_then(|_| std::fs::rename(&copy, &beside));
    if result.is_err() {
        let _ = std::fs::remove_file(&copy);
    }
    result
}

/// The next [`build`] of `source` compiles it, also if nothing changed.
pub fn forget(source: &Path, cache: &Path) {
    let _ = std::fs::remove_file(build_folder(source, cache).join("key"));
}

/// What the last [`build`] of `source` made, if that worked, whatever is in the file now.
pub fn last_program(source: &Path, cache: &Path) -> Option<PathBuf> {
    let folder = build_folder(source, cache);
    let program = folder.join(PROGRAM);
    (folder.join("key").is_file() && program.is_file()).then_some(program)
}

fn build_as(
    settings: &CompilerSettings,
    compiler: &Compiler,
    source: &Path,
    cache: &Path,
    stopper: &Stopper,
    debug: bool,
) -> io::Result<Built> {
    let code = std::fs::read(source)?;
    let mut folder = build_folder(source, cache);
    if debug {
        folder.as_mut_os_string().push("-debug");
    }
    std::fs::create_dir_all(&folder)?;
    let headers = headers(cache)?;
    let program = folder.join(PROGRAM);
    let (key_file, log_file) = (folder.join("key"), folder.join("log"));
    let name = Path::new(source.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let plain_folder = plain_path(&folder);
    let output = plain_folder.join(program.file_name().unwrap_or_default());
    let headers = plain_path(&headers);
    let system = System::CURRENT;
    let copy = plain_folder.join(DEBUG_NAME);
    let text = String::from_utf8_lossy(&code);
    // Another file of the student's may have changed, so a file that includes one is always built.
    let alone = !text.lines().any(|l| {
        l.trim_start()
            .strip_prefix('#')
            .is_some_and(|l| l.trim_start().starts_with("include") && l.contains('"'))
    });
    let mut arguments = if debug {
        std::fs::write(&copy, &code)?;
        let start = plain_folder.join("start.cpp");
        std::fs::write(&start, DEBUG_START)?;
        // These take away what the debugger reads.
        let mut settings = settings.clone();
        settings.set("-s", false);
        settings.set("-flto", false);
        let mut all = arguments(&settings, compiler, system, &headers, &copy, &output);
        // The last one counts. The copy's includes are beside the student's file.
        all.extend(["-O0", "-g", "-iquote", "."].map(OsString::from));
        // With a reason for the trap, Clang 21 and later give it no line in the code.
        if system == System::Mac && compiler.family == Family::Clang && compiler.major >= 21 {
            all.push("-fsanitize-debug-trap-reasons=none".into());
        }
        all.push(start.into());
        all
    } else {
        arguments(settings, compiler, system, &headers, name, &output)
    };
    let commands = system != System::Windows && (calls_system(&text) || !alone);
    if commands {
        let file = plain_folder.join("windows-commands.cpp");
        std::fs::write(&file, WINDOWS_COMMANDS)?;
        arguments.push(file.into());
    }

    let shown = display(Path::new(compiler.path.file_name().unwrap_or_default()), &arguments);
    let key = {
        let mut parts: Vec<&[u8]> = vec![&code, compiler.version.as_bytes()];
        parts.push(compiler.path.as_os_str().as_encoded_bytes());
        parts.extend(arguments.iter().map(|a| a.as_encoded_bytes()));
        if commands {
            parts.push(WINDOWS_COMMANDS.as_bytes());
        }
        format!("{:016x}", fnv(&parts))
    };
    if alone && program.is_file() && std::fs::read_to_string(&key_file).is_ok_and(|old| old == key)
    {
        let log = std::fs::read_to_string(&log_file).unwrap_or_default();
        return Ok(Built {
            program: Some(program),
            diagnostics: diagnostics::parse(&log),
            log,
            reused: true,
            command: shown,
            status: Some(0),
            took: Duration::ZERO,
        });
    }
    let _ = std::fs::remove_file(&key_file);
    // Fails while the program still runs on Windows. Then the compiler says so.
    let _ = std::fs::remove_file(&program);

    let mut command = process::command(&compiler.path);
    command
        .args(&arguments)
        .current_dir(
            source.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")),
        )
        // Errors in English, which is what `diagnostics` reads and what students can search for.
        .env("LC_ALL", if cfg!(target_os = "macos") { "en_US.UTF-8" } else { "C.UTF-8" })
        .env_remove("GCC_COLORS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(bin) = compiler.path.parent() {
        command.env("PATH", process::path_with(bin));
    }

    let started = Instant::now();
    let mut child = stopper.start(|| command.spawn())?;
    let mut output = Vec::new();
    if let Some(mut stderr) = child.stderr.take() {
        stderr.by_ref().take(MAX_LOG as u64).read_to_end(&mut output)?;
        // Keep reading, or the compiler would wait for ever to print the rest.
        io::copy(&mut stderr, &mut io::sink())?;
    }
    stopper.ended();
    let status = child.wait()?;
    if stopper.is_stopped() {
        return Err(io::ErrorKind::Interrupted.into());
    }

    let mut log = String::from_utf8_lossy(&output).into_owned();
    if debug {
        log = log.replace(&*copy.to_string_lossy(), &name.to_string_lossy());
    }
    let done = status.success() && program.is_file();
    if done {
        std::fs::write(&log_file, &log)?;
        std::fs::write(&key_file, key)?;
    }
    Ok(Built {
        program: done.then_some(program),
        diagnostics: diagnostics::parse(&log),
        log,
        reused: false,
        command: shown,
        status: status.code(),
        took: started.elapsed(),
    })
}

/// The folder with RustBlock's `bits/stdc++.h`.
pub fn headers(cache: &Path) -> io::Result<PathBuf> {
    let folder = cache.join("include");
    let file = folder.join("bits/stdc++.h");
    if !std::fs::read(&file).is_ok_and(|old| old == ALL_HEADERS.as_bytes()) {
        crate::files::write_atomic(&file, ALL_HEADERS.as_bytes())?;
    }
    Ok(folder)
}

/// Removes programs that were not built again for a month.
pub fn forget_old_builds(cache: &Path) {
    let Ok(folders) = std::fs::read_dir(cache.join("build")) else {
        return;
    };
    let month = Duration::from_secs(30 * 24 * 60 * 60);
    for folder in folders.flatten() {
        let age = std::fs::metadata(folder.path().join("key"))
            .or_else(|_| folder.metadata())
            .and_then(|data| data.modified())
            .ok()
            .and_then(|time| SystemTime::now().duration_since(time).ok());
        if age.is_some_and(|age| age > month) {
            let _ = std::fs::remove_dir_all(folder.path());
        }
    }
}

/// A path that an older MinGW can read. It knows only the letters of the computer's own language,
/// so for a path with others, such as a Vietnamese user name, Windows gives the short name.
pub(crate) fn plain_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if !path.as_os_str().is_ascii() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetShortPathNameW(long: *const u16, short: *mut u16, size: u32) -> u32;
        }
        let long: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut short = vec![0u16; 1024];
        // SAFETY: `long` ends in a zero and `short` has the size that is given.
        let length =
            unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) };
        if length > 0 && (length as usize) < short.len() {
            return OsString::from_wide(&short[..length as usize]).into();
        }
    }
    path.to_path_buf()
}

/// FNV-1a. The standard library's hash may change with the Rust version, and this one is on disk.
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |byte: u8| hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    for part in parts {
        part.len().to_le_bytes().into_iter().for_each(&mut add);
        part.iter().copied().for_each(&mut add);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Logging, Optimisation};
    use crate::toolchain;

    fn gcc(major: u32) -> Compiler {
        Compiler { path: "g++".into(), family: Family::Gcc, major, version: String::new() }
    }

    fn shown(settings: &CompilerSettings, compiler: &Compiler, system: System) -> String {
        let all = arguments(
            settings,
            compiler,
            system,
            Path::new("inc"),
            Path::new("bài 1.cpp"),
            Path::new("p"),
        );
        display(&compiler.path, &all)
    }

    #[test]
    fn every_setting_reaches_the_command() {
        let defaults = CompilerSettings::default();
        assert_eq!(
            shown(&defaults, &gcc(13), System::Windows),
            "g++ -std=c++17 -O2 -Wall -Wl,--stack,134217728 \"bài 1.cpp\" -o p"
        );
        let clang = Compiler {
            path: "clang++".into(),
            family: Family::Clang,
            major: 17,
            version: String::new(),
        };
        assert_eq!(
            shown(&defaults, &clang, System::Mac),
            "clang++ -std=c++17 -O2 -Wall -I inc -Wl,-stack_size,0x8000000 -fsanitize=integer-divide-by-zero -fsanitize-trap=integer-divide-by-zero \"bài 1.cpp\" -o p"
        );
        let all = CompilerSettings {
            standard: Standard::Cpp20,
            optimisation: Optimisation::Ofast,
            wall: false,
            wextra: true,
            wshadow: true,
            flags: vec!["-static".into(), "-Wfatal-errors".into(), "--not-known".into()],
            stack_mb: 256,
            extra: "-march=native".into(),
            defines: "LOCAL".into(),
            linker: "-lm".into(),
            include_folders: "../lib".into(),
            library_folders: "../bin".into(),
            max_errors: 5,
            logging: Logging::default(),
            compiler: None,
        };
        assert_eq!(
            shown(&all, &gcc(8), System::Windows),
            "g++ -std=c++2a -Ofast -Wextra -Wshadow -Wfatal-errors -static -fmax-errors=5 -DLOCAL -I../lib -march=native -Wl,--stack,268435456 \"bài 1.cpp\" -L../bin -lm -o p"
        );
        assert!(!shown(&all, &clang, System::Mac).contains("-static"));
        assert!(shown(&all, &clang, System::Mac).contains("-ferror-limit=5"));
    }

    #[test]
    fn a_file_name_is_never_an_option() {
        let all = arguments(
            &CompilerSettings::default(),
            &gcc(13),
            System::Linux,
            Path::new("i"),
            Path::new("-a.cpp"),
            Path::new("p"),
        );
        assert!(all.contains(&Path::new(".").join("-a.cpp").into()));
    }

    /// The tests from here on need a compiler, which the computers that build RustBlock have.
    struct Bench {
        folder: tempfile::TempDir,
        compiler: Compiler,
        settings: CompilerSettings,
    }

    impl Bench {
        fn new() -> Self {
            Self {
                folder: tempfile::tempdir().unwrap(),
                compiler: toolchain::compiler(None).expect("a C++ compiler"),
                settings: CompilerSettings::default(),
            }
        }

        fn build(&self, name: &str, code: &str) -> Built {
            let source = self.folder.path().join("bài tập").join(name);
            std::fs::create_dir_all(source.parent().unwrap()).unwrap();
            std::fs::write(&source, code).unwrap();
            let cache = self.folder.path().join("cache");
            build(&self.settings, &self.compiler, &source, &cache, &Stopper::default()).unwrap()
        }
    }

    #[test]
    fn builds_and_reuses() {
        let mut bench = Bench::new();
        let code = "#include <bits/stdc++.h>\nint main() { int a; std::cout << 1; }\n";
        let first = bench.build("bài 1.cpp", code);
        assert!(first.program.is_some(), "{}", first.log);
        assert_eq!(first.diagnostics.len(), 1, "one warning: {}", first.log);
        assert!(first.diagnostics[0].is_in(Path::new("bài 1.cpp")));
        let again = bench.build("bài 1.cpp", code);
        assert!(again.reused);
        assert_eq!(again.diagnostics, first.diagnostics, "warnings stay");
        bench.settings.wall = false;
        let other = bench.build("bài 1.cpp", code);
        assert!(!other.reused && other.diagnostics.is_empty());
    }

    #[test]
    fn puts_the_program_beside_the_code() {
        let bench = Bench::new();
        let code = |n: u32| format!("int main() {{ return {n}; }}\n");
        let source = bench.folder.path().join("bài tập/bài 1.cpp");
        let beside = source.with_extension(std::env::consts::EXE_EXTENSION);
        let returns = || process::command(&beside).status().unwrap().code();
        for n in [3, 4] {
            let built = bench.build("bài 1.cpp", &code(n));
            place_beside(&source, &built.program.unwrap()).unwrap();
            assert_eq!(returns(), Some(n as i32));
        }
        // Something else with that name is the student's.
        let built = bench.build("bài 1.cpp", &code(5));
        std::fs::write(&beside, "my notes").unwrap();
        assert!(place_beside(&source, &built.program.unwrap()).is_err());
        assert_eq!(std::fs::read_to_string(&beside).unwrap(), "my notes");
        let left = std::fs::read_dir(source.parent().unwrap()).unwrap().count();
        assert_eq!(left, 2, "no copy is left behind");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_understands_commands_of_windows() {
        assert!(calls_system("x = std::system (\"a\")"));
        assert!(!calls_system("chrono::system_clock::now(); my_system(1);"));
        let mut bench = Bench::new();
        bench.settings.wextra = true;
        bench.settings.wshadow = true;
        bench.settings.extra = "-Werror".into();
        let folder = bench.folder.path().join("bài tập");
        std::fs::create_dir_all(folder.join("thu muc")).unwrap();
        let file = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        file("a", "1 2\n3");
        file("same", "1 2\r\n3\r\n");
        file("case", "1  2\n3\n");
        file("b", "1 2\n4\n");
        file("long", "1 2\n3\n\n");
        file("thu muc/a b", "1 2\n3\n");
        let built = bench.build("bai.cpp", "int main(int n, char**) { return n == 1 ? 0 : 7; }\n");
        place_beside(&folder.join("bai.cpp"), &built.program.unwrap()).unwrap();
        let runner = bench.build(
            "gen.cpp",
            "#include <cstdio>\n#include <cstdlib>\n\
             int main(int, char** a) { printf(\"=%d\", std::system(a[1])); }\n",
        );
        assert!(runner.diagnostics.is_empty(), "{}", runner.log);
        let runner = runner.program.expect(&runner.log);
        let run = |command: &str| {
            let mut run = process::command(&runner);
            let output = run.arg(command).current_dir(&folder).output().unwrap();
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        for (command, wanted) in [
            ("bai.exe", 0),
            ("BAI.EXE 1", if cfg!(target_os = "macos") { 7 } else { 127 }),
            ("bai", 0),
            (r".\bai.exe 1", 7),
            ("\"bai.exe\" 1 > nul 2>&1", 7),
            ("bai.exe < a > nul && fc a b >nul", 1),
            ("fc a same > nul", 0),
            ("fc a b > NUL", 1),
            ("fc a long > nul", 1),
            ("fc a case > nul", 1),
            ("fc /w a case > nul", 0),
            ("fc a missing > nul", 2),
            (r#"fc a "thu muc\a b" > nul"#, 0),
            (r"copy /y a thu.txt > nul && fc a thu.txt > nul && del thu.txt", 0),
            ("fc a thu.txt > nul", 2),
            // Those of the Mac are as they were, with the number in the upper half.
            ("./bai", 0),
            ("./bai 1", 7 << 8),
            ("cmp -s a b", 1 << 8),
            ("test -f a", 0),
        ] {
            assert_eq!(run(command), format!("={wanted}"), "{command}");
        }
        assert!(run("fc a same").contains("FC: no differences encountered"));
        let different = run("fc a b");
        assert!(different.contains("***** a (2)\n3\n***** b (2)\n4\n"), "{different}");
        assert!(!folder.join("nul").exists());
        // In what is debugged too.
        let source = folder.join("gen.cpp");
        let (compiler, cache) = (&bench.compiler, bench.folder.path().join("cache"));
        let stopper = Stopper::default();
        let built = build_for_debugger(&bench.settings, compiler, &source, &cache, &stopper);
        assert!(built.unwrap().program.is_some());
    }

    #[test]
    fn a_debug_build_names_the_real_file_in_errors() {
        let bench = Bench::new();
        let build = |code: &str| {
            let source = bench.folder.path().join("bài 1.cpp");
            std::fs::write(bench.folder.path().join("mine.h"), "int two() { return 2; }\n")
                .unwrap();
            std::fs::write(&source, code).unwrap();
            let (settings, compiler) = (&bench.settings, &bench.compiler);
            let cache = bench.folder.path().join("cache");
            build_for_debugger(settings, compiler, &source, &cache, &Stopper::default()).unwrap()
        };
        let good = build("#include \"mine.h\"\nint main() { return two(); }");
        assert!(good.program.is_some(), "{}", good.log);
        let bad = build("int main() {\n  return x;\n}");
        assert!(bad.program.is_none());
        assert!(bad.diagnostics[0].is_in(Path::new("bài 1.cpp")), "{}", bad.log);
        assert_eq!(bad.diagnostics[0].line, 2);
    }

    #[test]
    fn errors_leave_no_old_program() {
        let bench = Bench::new();
        assert!(bench.build("a.cpp", "int main() {}").program.is_some());
        let built = bench.build("a.cpp", "int main() { return x; }");
        assert!(built.program.is_none());
        assert_eq!((built.diagnostics[0].line, built.diagnostics[0].column), (1, 21));
        assert!(!bench.build("a.cpp", "int main() {}").reused);
    }

    #[test]
    fn the_last_program_stays_until_a_build_fails() {
        let bench = Bench::new();
        let source = bench.folder.path().join("bài tập/a.cpp");
        let cache = bench.folder.path().join("cache");
        assert_eq!(last_program(&source, &cache), None);
        let built = bench.build("a.cpp", "int main() {}");
        assert_eq!(built.status, Some(0));
        assert!(built.command.contains("-std=c++17 -O2 -Wall"), "{}", built.command);
        assert!(built.command.contains("a.cpp"), "{}", built.command);
        assert!(!built.command.starts_with('/'), "{}", built.command);
        std::fs::write(&source, "int main() { changed }").unwrap();
        assert_eq!(last_program(&source, &cache), built.program);
        let bad = bench.build("a.cpp", "int main() { changed }");
        assert_eq!(bad.status, Some(1));
        assert_eq!(last_program(&source, &cache), None);
    }

    #[test]
    fn a_rebuild_compiles_what_has_not_changed() {
        let bench = Bench::new();
        bench.build("a.cpp", "int main() {}");
        assert!(bench.build("a.cpp", "int main() {}").reused);
        forget(&bench.folder.path().join("bài tập/a.cpp"), &bench.folder.path().join("cache"));
        assert!(!bench.build("a.cpp", "int main() {}").reused);
    }

    #[test]
    fn a_compiler_can_be_stopped() {
        let bench = Bench::new();
        let source = bench.folder.path().join("slow.cpp");
        let code = "template<int A, int B> struct F { static const long v = F<A-1, B*2>::v + F<A-1, B*2+1>::v; };\n\
            template<int B> struct F<0, B> { static const long v = B; };\nint main() { return F<24, 0>::v; }\n";
        std::fs::write(&source, code).unwrap();
        let stopper = Stopper::default();
        let other = stopper.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            other.stop();
        });
        let started = std::time::Instant::now();
        let result = build(
            &bench.settings,
            &bench.compiler,
            &source,
            &bench.folder.path().join("c"),
            &stopper,
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
