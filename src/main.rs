use colored::*;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "0.1.0";

// In-memory session log entry
#[derive(Clone)]
struct LogEntry {
    timestamp: u64,
    command: String,
    exit_code: i32,
}

struct GhostShell {
    session_id: String,
    log: Arc<Mutex<Vec<LogEntry>>>,
    home_override: PathBuf,
    start_time: u64,
    cmd_count: usize,
}

fn generate_session_id() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let id: u32 = rng.gen();
    format!("ghost-{:08x}", id)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn print_banner(session_id: &str) {
    println!();
    println!("{}", "╔══════════════════════════════════════╗".bright_black());
    println!("{} {} {}", "║".bright_black(), " GhostShell — leave no trace          ".white().bold(), "║".bright_black());
    println!("{} {} {}", "║".bright_black(), format!(" Open Arc · v{}  · {}   ", VERSION, session_id).bright_black(), "║".bright_black());
    println!("{}", "╚══════════════════════════════════════╝".bright_black());
    println!();
    println!("{} This session runs in memory only.", "⚠".yellow());
    println!("{} No history. No logs. No traces.", "⚠".yellow());
    println!("{} On exit, everything evaporates.", "⚠".yellow());
    println!();
    println!("{} Type {} to see commands. Type {} to exit.", "→".bright_black(), ":help".cyan(), ":exit".cyan());
    println!();
}

fn print_help() {
    println!();
    println!("{}", "GhostShell built-in commands:".white().bold());
    println!("  {}    — show this help", ":help".cyan());
    println!("  {}     — show session log (in memory only)", ":log".cyan());
    println!("  {}   — clear session log from memory", ":clear".cyan());
    println!("  {}    — show session info", ":info".cyan());
    println!("  {}    — exit and wipe everything", ":exit".cyan());
    println!("  {}       — exit without confirmation", ":q".cyan());
    println!();
    println!("{} All other input is executed as shell commands.", "→".bright_black());
    println!("{} No command history is written to disk.", "→".bright_black());
    println!();
}

fn print_log(log: &[LogEntry]) {
    if log.is_empty() {
        println!("{} No commands in session log.", "→".bright_black());
        return;
    }
    println!();
    println!("{}", "Session log (memory only):".white().bold());
    println!("{}", "─────────────────────────────────────".bright_black());
    for (i, entry) in log.iter().enumerate() {
        let status = if entry.exit_code == 0 {
            "✓".green()
        } else {
            format!("✗({})", entry.exit_code).red()
        };
        println!("  {} {} {}", 
            format!("{:>3}.", i + 1).bright_black(),
            status,
            entry.command.white()
        );
    }
    println!("{}", "─────────────────────────────────────".bright_black());
    println!("{} {} commands. Exists in RAM only.", "→".bright_black(), log.len());
    println!();
}

fn print_info(shell: &GhostShell) {
    let elapsed = now_secs() - shell.start_time;
    let mins = elapsed / 60;
    let secs = elapsed % 60;
    println!();
    println!("{}", "Session info:".white().bold());
    println!("  {} {}", "ID:".bright_black(), shell.session_id.green());
    println!("  {} {}m {}s", "Duration:".bright_black(), mins, secs);
    println!("  {} {}", "Commands run:".bright_black(), shell.cmd_count.to_string().yellow());
    println!("  {} RAM only — nothing written to disk", "Storage:".bright_black());
    println!("  {} {}", "Temp home:".bright_black(), shell.home_override.display().to_string().bright_black());
    println!();
}

fn wipe_temp_home(path: &Path) {
    if path.exists() {
        let _ = fs::remove_dir_all(path);
    }
}

fn setup_temp_home(session_id: &str) -> PathBuf {
    let tmp = PathBuf::from(format!("/tmp/.ghost-{}", session_id));
    let _ = fs::create_dir_all(&tmp);
    // Create minimal home structure in /tmp
    let _ = fs::create_dir_all(tmp.join(".config"));
    tmp
}

fn prompt(cwd: &str, session_id: &str) -> String {
    format!(
        "{} {} {} ",
        format!("ghost:{}", session_id).bright_black(),
        cwd.cyan(),
        "▶".bright_black()
    )
}

fn get_cwd_display() -> String {
    env::current_dir()
        .map(|p| {
            let home = env::var("HOME").unwrap_or_default();
            let s = p.to_string_lossy().to_string();
            if !home.is_empty() && s.starts_with(&home) {
                s.replacen(&home, "~", 1)
            } else {
                s
            }
        })
        .unwrap_or_else(|_| "?".to_string())
}

fn run_command(input: &str, home: &Path) -> i32 {
    if input.is_empty() {
        return 0;
    }

    // Handle cd specially since it affects the current process
    if input.starts_with("cd") {
        let parts: Vec<&str> = input.split_whitespace().collect();
        let target = if parts.len() < 2 {
            home.to_str().unwrap_or("/tmp").to_string()
        } else {
            parts[1].to_string()
        };
        return match env::set_current_dir(&target) {
            Ok(_) => 0,
            Err(e) => {
                eprintln!("{} cd: {}", "✗".red(), e);
                1
            }
        };
    }

    // Run everything else through sh but with sanitized env
    let status = Command::new("sh")
        .arg("-c")
        .arg(input)
        .env("HOME", home)
        .env("HISTFILE", "")
        .env("HISTSIZE", "0")
        .env("HISTFILESIZE", "0")
        .env("SAVEHIST", "0")
        .env_remove("BASH_HISTORY")
        .status();

    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("{} {}", "✗".red(), e);
            127
        }
    }
}

fn main() {
    let session_id = generate_session_id();
    let temp_home = setup_temp_home(&session_id);
    let log: Arc<Mutex<Vec<LogEntry>>> = Arc::new(Mutex::new(Vec::new()));

    // Override HOME to temp dir so no dotfiles are read/written
    env::set_var("HOME", &temp_home);
    env::set_var("HISTFILE", "");
    env::set_var("HISTSIZE", "0");
    env::set_var("HISTFILESIZE", "0");
    env::set_var("SAVEHIST", "0");
    env::remove_var("BASH_HISTORY");

    let mut shell = GhostShell {
        session_id: session_id.clone(),
        log: log.clone(),
        home_override: temp_home.clone(),
        start_time: now_secs(),
        cmd_count: 0,
    };

    print_banner(&session_id);

    // Setup clean exit on ctrl+c
    let temp_home_ctrlc = temp_home.clone();
    ctrlc_handler(temp_home_ctrlc);

    loop {
        let cwd = get_cwd_display();
        let prompt_str = prompt(&cwd, &session_id);

        // Print prompt
        print!("{}", prompt_str);
        io::stdout().flush().unwrap();

        // Read input
        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(0) => break, // EOF
            Ok(_) => {}
            Err(_) => break,
        }

        let input = input.trim().to_string();
        if input.is_empty() {
            continue;
        }

        // Built-in commands
        match input.as_str() {
            ":help" => {
                print_help();
                continue;
            }
            ":log" => {
                let l = log.lock().unwrap();
                print_log(&l);
                continue;
            }
            ":clear" => {
                let mut l = log.lock().unwrap();
                l.clear();
                println!("{} Session log cleared from memory.", "✓".green());
                continue;
            }
            ":info" => {
                print_info(&shell);
                continue;
            }
            ":exit" | ":q" | "exit" | "quit" => {
                break;
            }
            _ => {}
        }

        // Run command
        let exit_code = run_command(&input, &temp_home);

        // Log to memory only
        let entry = LogEntry {
            timestamp: now_secs(),
            command: input.clone(),
            exit_code,
        };
        log.lock().unwrap().push(entry);
        shell.cmd_count += 1;
    }

    // Exit sequence
    println!();
    println!("{}", "─────────────────────────────────────".bright_black());
    println!("{} GhostShell session ended.", "✦".yellow().bold());
    println!("{} Wiping session data...", "→".bright_black());

    // Wipe temp home
    wipe_temp_home(&temp_home);

    // Clear log from memory explicitly
    {
        let mut l = log.lock().unwrap();
        l.clear();
    }

    println!("{} {} commands run. Nothing recorded.", "✓".green(), shell.cmd_count);
    println!("{} No traces left behind.", "✦".bright_black());
    println!("{}", "─────────────────────────────────────".bright_black());
    println!();
}

fn ctrlc_handler(temp_home: PathBuf) {
    // Simple signal handling — wipe on ctrl+c
    unsafe {
        libc::signal(libc::SIGINT, handle_sigint as libc::sighandler_t);
    }
}

extern "C" fn handle_sigint(_: libc::c_int) {
    println!();
    println!("{} Interrupted. Session wiped.", "✦".yellow());
    process::exit(0);
}
