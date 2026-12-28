use game_boost_controls::{set_thread_affinity, set_thread_nice};
use std::{collections::BTreeMap, env, fs, process::ExitCode};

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
    if let Some(cpu) = cpus.iter().find(|&&cpu| cpu >= libc::CPU_SETSIZE as usize) {
        return Err(format!(
            "CPU index {cpu} exceeds the supported maximum {}",
            libc::CPU_SETSIZE - 1
        ));
    }
    let mut cpus = cpus;
    cpus.sort_unstable();
    cpus.dedup();

    let nice = args[2]
        .parse::<i32>()
        .map_err(|_| "nice value must be an integer".to_owned())?;
    if !(-20..=19).contains(&nice) {
        return Err("nice value must be between -20 and 19".into());
    }

    let mut process_count = 0;
    let mut thread_count = 0;
    let mut failures = 0;
    let mut affinity_adjustments = BTreeMap::<(Vec<usize>, Vec<usize>), usize>::new();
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
            let allowed = read_allowed_cpu_list(pid, tid);
            let (thread_cpus, adjusted) = match &allowed {
                Some(allowed) => compatible_cpus(&cpus, allowed),
                None => (cpus.clone(), false),
            };
            if let (true, Some(allowed)) = (adjusted, allowed.as_ref()) {
                *affinity_adjustments
                    .entry((thread_cpus.clone(), allowed.clone()))
                    .or_default() += 1;
            }

            let affinity = set_thread_affinity(tid, &thread_cpus);
            let priority = set_thread_nice(tid, nice);
            for (setting, result) in [("affinity", affinity), ("nice", priority)] {
                if let Err(error) = result {
                    if setting == "affinity" && error.kind() == std::io::ErrorKind::InvalidInput {
                        eprintln!(
                            "TID {tid}: affinity failed (requested CPUs {cpus:?}, \
                             applied CPUs {thread_cpus:?}, allowed CPUs {allowed:?}): {error}"
                        );
                    } else {
                        eprintln!("TID {tid}: {setting} failed: {error}");
                    }
                    failures += 1;
                }
            }
        }
    }

    if process_count == 0 {
        return Err(format!("no running process found for package {package}"));
    }
    if thread_count == 0 {
        return Err(format!("no threads found for package {package}"));
    }
    for ((applied, allowed), count) in affinity_adjustments {
        eprintln!(
            "Adjusted affinity for {count} thread(s): requested CPUs {cpus:?} \
             were constrained to {applied:?} by allowed CPUs {allowed:?}."
        );
    }
    println!("Matched {process_count} process(es), {thread_count} thread(s); {failures} setting(s) failed.");
    if failures != 0 {
        return Err(format!("{failures} thread setting(s) failed"));
    }
    Ok(())
}

fn read_allowed_cpu_list(pid: libc::pid_t, tid: libc::pid_t) -> Option<Vec<usize>> {
    let status = fs::read_to_string(format!("/proc/{pid}/task/{tid}/status")).ok()?;
    parse_allowed_cpu_list(&status)
}

fn parse_allowed_cpu_list(status: &str) -> Option<Vec<usize>> {
    status.lines().find_map(|line| {
        line.strip_prefix("Cpus_allowed_list:")
            .and_then(|value| parse_cpu_list(value.trim()))
    })
}

fn parse_cpu_list(value: &str) -> Option<Vec<usize>> {
    let mut cpus = Vec::new();
    for range in value.split(',') {
        let (start, end) = match range.split_once('-') {
            Some((start, end)) => (start.parse::<usize>().ok()?, end.parse::<usize>().ok()?),
            None => {
                let cpu = range.parse::<usize>().ok()?;
                (cpu, cpu)
            }
        };
        if start > end || end >= libc::CPU_SETSIZE as usize {
            return None;
        }
        cpus.extend(start..=end);
    }
    cpus.sort_unstable();
    cpus.dedup();
    (!cpus.is_empty()).then_some(cpus)
}

fn compatible_cpus(requested: &[usize], allowed: &[usize]) -> (Vec<usize>, bool) {
    let mut applicable: Vec<_> = requested
        .iter()
        .copied()
        .filter(|cpu| allowed.binary_search(cpu).is_ok())
        .collect();
    if applicable.is_empty() {
        applicable = allowed.to_vec();
    }
    let adjusted = applicable != requested;
    (applicable, adjusted)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_allowed_cpu_list_from_proc_status() {
        let status = "Name:\ttest\nCpus_allowed_list:\t0-3,6\n";
        assert_eq!(parse_allowed_cpu_list(status), Some(vec![0, 1, 2, 3, 6]));
    }

    #[test]
    fn affinity_uses_only_requested_cpus_allowed_to_the_thread() {
        assert_eq!(compatible_cpus(&[1, 4], &[0, 1, 2, 3]), (vec![1], true));
    }

    #[test]
    fn affinity_falls_back_to_thread_allowed_cpus_when_there_is_no_overlap() {
        assert_eq!(
            compatible_cpus(&[4, 5], &[0, 1, 2, 3]),
            (vec![0, 1, 2, 3], true)
        );
    }

    #[test]
    fn parses_cpu_ranges_and_rejects_malformed_lists() {
        assert_eq!(parse_cpu_list("0-2,4,6-7"), Some(vec![0, 1, 2, 4, 6, 7]));
        assert_eq!(parse_cpu_list("3-1"), None);
        assert_eq!(parse_cpu_list("0,not-a-cpu"), None);
    }
}
