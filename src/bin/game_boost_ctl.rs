use game_boost_controls::{set_thread_affinity, set_thread_nice};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: game_boost_ctl <package> <cpu-list> <nice>".into());
    }

    let package = &args[0];
    if !valid_package(package) {
        return Err("invalid Android package name".into());
    }

    let cpus = args[1]
        .split(',')
        .map(|cpu| {
            cpu.parse::<usize>()
                .map_err(|_| format!("invalid CPU index: {cpu}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if cpus.is_empty() {
        return Err("CPU list must not be empty".into());
    }
    let nice = args[2]
        .parse::<i32>()
        .map_err(|_| "nice value must be an integer".to_owned())?;
    if !(-20..=19).contains(&nice) {
        return Err("nice value must be between -20 and 19".into());
    }

    let mut process_count = 0;
    let mut thread_count = 0;
    let mut failures = 0;
    for process in fs::read_dir("/proc").map_err(|e| format!("cannot scan /proc: {e}"))? {
        let process = process.map_err(|e| format!("cannot read /proc entry: {e}"))?;
        let Some(pid) = process
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<libc::pid_t>().ok())
        else {
            continue;
        };
        let cmdline = match fs::read(format!("/proc/{pid}/cmdline")) {
            Ok(cmdline) => cmdline,
            Err(_) => continue,
        };
        let process_name = cmdline
            .split(|byte| *byte == 0)
            .next()
            .and_then(|name| std::str::from_utf8(name).ok())
            .unwrap_or_default();
        if process_name != package && !process_name.starts_with(&format!("{package}:")) {
            continue;
        }

        process_count += 1;
        let tasks = fs::read_dir(format!("/proc/{pid}/task"))
            .map_err(|e| format!("cannot read threads for PID {pid}: {e}"))?;
        for task in tasks {
            let task = task.map_err(|e| format!("cannot read thread entry for PID {pid}: {e}"))?;
            let Some(tid) = task
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<libc::pid_t>().ok())
            else {
                continue;
            };
            thread_count += 1;
            let affinity = set_thread_affinity(tid, &cpus);
            let priority = set_thread_nice(tid, nice);
            for (setting, result) in [("affinity", affinity), ("nice", priority)] {
                if let Err(error) = result {
                    eprintln!("TID {tid}: {setting} failed: {error}");
                    failures += 1;
                }
            }
        }
    }

    if process_count == 0 {
        return Err(format!("no running process found for package {package}"));
    }
    println!("Matched {process_count} process(es), {thread_count} thread(s); {failures} setting(s) failed.");
    if failures != 0 {
        return Err(format!("{failures} thread setting(s) failed"));
    }
    Ok(())
}

fn valid_package(package: &str) -> bool {
    !package.is_empty()
        && package.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}
