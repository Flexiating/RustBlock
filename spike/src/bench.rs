//! Measures the window from inside and prints one line of JSON. The times come from the app's own clock: they leave out
//! the keyboard, the system and the screen.

use std::sync::mpsc::{Receiver, channel};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpu_time::ProcessTime;
use floem::Application;
use floem::Timer;
use floem::automation::{AutomationHandle, SyntheticInput};
use floem::kurbo::Point;

use futures::executor::block_on;

const KEYS: usize = 200;
const IDLE: Duration = Duration::from_secs(10);

/// Runs `then` when the frame that shows the current change has been painted.
pub fn after_paint(then: impl FnOnce() + 'static) {
    Timer::next_frame(move || {
        Timer::after(Duration::ZERO, then);
    });
}

pub struct Marks {
    pub first_paint: Receiver<Instant>,
    pub key_paint: Receiver<Instant>,
}

/// Milliseconds from the start of the process (given by the script in `SPIKE_START_MS`) to now.
fn since_launch() -> Option<f64> {
    let start: f64 = std::env::var("SPIKE_START_MS").ok()?.trim().parse().ok()?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs_f64()
        * 1000.0;
    Some(now - start)
}

fn memory_mb() -> f64 {
    memory_stats::memory_stats().map_or(0.0, |m| m.physical_mem as f64 / 1048576.0)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

pub fn start(main_start: Instant, marks: Marks) {
    let launch_offset = since_launch().map(|ms| ms - main_start.elapsed().as_secs_f64() * 1000.0);
    let handle = AutomationHandle::new();
    let (failed, _keep) = channel::<String>();
    std::thread::spawn(move || {
        if let Err(error) = run(&handle, main_start, launch_offset, &marks) {
            eprintln!("bench failed: {error}");
            let _ = failed.send(error);
            std::process::exit(1);
        }
        Application::quit();
    });
}

fn run(
    handle: &AutomationHandle,
    main_start: Instant,
    launch_offset: Option<f64>,
    marks: &Marks,
) -> Result<(), String> {
    let wait = Duration::from_secs(60);
    let shown = marks
        .first_paint
        .recv_timeout(wait)
        .map_err(|e| format!("first paint: {e}"))?;
    let start_ms = (shown - main_start).as_secs_f64() * 1000.0 + launch_offset.unwrap_or(0.0);
    sleep(Duration::from_secs(2));
    let memory_open = memory_mb();

    let window = block_on(handle.windows()).map_err(|e| e.to_string())?[0].clone();
    let send = |input| block_on(handle.input(window.id, input)).map_err(|e| e.to_string());
    let (point, button, modifiers) = (
        Point::new(600.0, 300.0),
        Default::default(),
        Default::default(),
    );
    send(SyntheticInput::PointerDown {
        point,
        button,
        modifiers,
    })?;
    send(SyntheticInput::PointerUp {
        point,
        button,
        modifiers,
    })?;
    sleep(Duration::from_millis(500));

    let letters: Vec<char> = "int tong = 0; // tiếng Việt ".chars().collect();
    let mut delays = Vec::new();
    for i in 0..KEYS {
        // Steps that do not line up with the screen's frames.
        sleep(Duration::from_millis(40 + (i as u64 * 7) % 17));
        let sent = Instant::now();
        send(SyntheticInput::Text(letters[i % letters.len()].to_string()))?;
        let painted = marks
            .key_paint
            .recv_timeout(wait)
            .map_err(|e| format!("key {i}: {e}"))?;
        delays.push((painted - sent).as_secs_f64() * 1000.0);
    }
    delays.sort_by(f64::total_cmp);

    if let Ok(path) = std::env::var("SPIKE_SHOT") {
        let shot = block_on(handle.screenshot(window.id)).map_err(|e| e.to_string())?;
        let mut ppm = format!("P6\n{} {}\n255\n", shot.width, shot.height).into_bytes();
        ppm.extend(shot.data.chunks(4).flat_map(|p| &p[..3]));
        std::fs::write(path, ppm).map_err(|e| e.to_string())?;
    }

    sleep(Duration::from_secs(2));
    let (cpu, idle) = (ProcessTime::now(), Instant::now());
    sleep(IDLE);
    let idle_cpu = cpu.elapsed().as_secs_f64() / idle.elapsed().as_secs_f64() * 100.0;

    println!(
        "{{\"system\":\"{}-{}\",\"drawing\":\"{}\",\"start_counts_launch\":{},\"start_ms\":{:.0},\"memory_open_mb\":{:.1},\"memory_after_typing_mb\":{:.1},\"key_median_ms\":{:.1},\"key_p95_ms\":{:.1},\"key_max_ms\":{:.1},\"idle_cpu_percent\":{:.2},\"window\":\"{:.0}x{:.0}@{}\"}}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        if std::env::var("FLOEM_FORCE_TINY_SKIA").as_deref() == Ok("1") {
            "processor (forced)"
        } else {
            "graphics card, or processor if none"
        },
        launch_offset.is_some(),
        start_ms,
        memory_open,
        memory_mb(),
        percentile(&delays, 0.5),
        percentile(&delays, 0.95),
        percentile(&delays, 1.0),
        idle_cpu,
        window.size.width,
        window.size.height,
        window.scale,
    );
    Ok(())
}
