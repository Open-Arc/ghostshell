use colored::*;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "0.1.0";

#[derive(Clone)]
struct LogEntry {
    command: String,
    exit_code: i32,
}

struct Session {
    id: String,
    log: Arc<Mutex<Vec<LogEntry>>>,
    temp_home: PathBuf,
    cmd_count: usize,
}

fn generate_id() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    format!("ghost-{:08x}", rng.gen::<u32>())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn setup_temp_home(id: &str) -> PathBuf {
    let tmp = PathBuf::from(format!("/tmp/.{}", id));
    let _ = fs::create_dir_all(&tmp);
    tmp
}

fn wipe(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn get_cwd() -> String {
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

fn run(input: &str, home: &Path) -> i32 {
    if input.is_empty() {
        return 0;
    }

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
                eprintln!("cd: {}", e);
                1
            }
        };
    }

    match Command::new("sh")
        .arg("-c")
        .arg(input)
        .env("HOME", home)
        .env("HISTFILE", "")
        .env("HISTSIZE", "0")
        .env("HISTFILESIZE", "0")
        .env("SAVEHIST", "0")
        .env_remove("BASH_HISTORY")
        .status()
    {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("ghostshell: {}", e);
            127
        }
    }
}

fn main() {
    let id = generate_id();
    let temp_home = setup_temp_home(&id);
    let log: Arc<Mutex<Vec<LogEntry>>> = Arc::new(Mutex::new(Vec::new()));

    env::set_var("HOME", &temp_home);
    env::set_var("HISTFILE", "");
    env::set_var("HISTSIZE", "0");
    env::set_var("HISTFILESIZE", "0");
    env::set_var("SAVEHIST", "0");
    env::remove_var("BASH_HISTORY");

    let mut session = Session {
        id: id.clone(),
        log: log.clone(),
        temp_home: temp_home.clone(),
        cmd_count: 0,
    };

    // Setup sigint handler
    unsafe {
        libc::signal(libc::SIGINT, handle_sigint as *const () as libc::sighandler_t);
    }

    let start = now_secs();

    loop {
        let cwd = get_cwd();
        print!("{}:{} $ ", session.id.bright_black(), cwd);
        io::stdout().flush().unwrap();

        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }

        let input = input.trim().to_string();
        if input.is_empty() {
            continue;
        }

        match input.as_str() {
            ":help" => {
                println!("ghostshell {}", VERSION);
                println!();
                println!("built-in commands:");
                println!("  :help    show this");
                println!("  :log     show session log");
                println!("  :clear   clear session log");
                println!("  :info    show session info");
                println!("  :exit    exit and wipe");
                println!();
                println!("everything else runs as a shell command.");
                continue;
            }
            ":log" => {
                let l = log.lock().unwrap();
                if l.is_empty() {
                    println!("no commands in log.");
                } else {
                    for (i, e) in l.iter().enumerate() {
                        let status = if e.exit_code == 0 { "ok".green() } else { format!("exit {}", e.exit_code).red() };
                        println!("{:>3}  {}  {}", i + 1, status, e.command);
                    }
                }
                continue;
            }
            ":clear" => {
                log.lock().unwrap().clear();
                continue;
            }
            ":info" => {
                let elapsed = now_secs() - start;
                println!("session  {}", session.id);
                println!("uptime   {}m {}s", elapsed / 60, elapsed % 60);
                println!("commands {}", session.cmd_count);
                println!("storage  ram only");
                continue;
            }
            ":exit" | ":q" | "exit" | "quit" => break,
            _ => {}
        }

        let code = run(&input, &temp_home);
        log.lock().unwrap().push(LogEntry { command: input, exit_code: code });
        session.cmd_count += 1;
    }

    wipe(&temp_home);
    log.lock().unwrap().clear();
}

extern "C" fn handle_sigint(_: libc::c_int) {
    println!();
    process::exit(0);
}
