use anyhow::{bail, Context, Result};
use chrono::{Local, NaiveDate};
use clap::{Parser, Subcommand};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process;

#[derive(Parser)]
#[command(name = "tent", version, about = "Temporary workspace manager")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new workspace
    New {
        /// Workspace name
        name: String,
    },
    /// List workspaces
    Ls {
        /// Filter by keyword
        keyword: Option<String>,
    },
    /// Pick a workspace interactively (requires fzf)
    Open {
        /// Pre-filter keyword
        keyword: Option<String>,
    },
    /// Mark current workspace as keep (survives cleanup)
    Keep,
    /// Move current workspace to ~/projects as a permanent project
    Land {
        /// Project name (default: tent name without date prefix)
        name: Option<String>,
    },
    /// Remove old workspaces
    Cleanup {
        /// Older than N days
        #[arg(long, default_value_t = 30)]
        days: i64,
        /// Actually delete (default is dry run)
        #[arg(long)]
        force: bool,
    },
    /// Print shell integration code
    Init {
        /// Shell type (zsh, bash, fish)
        shell: String,
    },
    /// Generate man page (requires build with --features man)
    #[cfg(feature = "man")]
    Man,
}

fn tent_root() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME not set");
    std::env::var("TENT_ROOT")
        .map(|s| {
            if let Some(rest) = s.strip_prefix("~/") {
                PathBuf::from(&home).join(rest)
            } else {
                PathBuf::from(s)
            }
        })
        .unwrap_or_else(|_| PathBuf::from(&home).join("tent"))
}

struct TentEntry {
    name: String,
    path: PathBuf,
    date: Option<NaiveDate>,
    is_keep: bool,
}

fn list_tents() -> Vec<TentEntry> {
    let root = tent_root();
    let rd = match fs::read_dir(&root) {
        Ok(rd) => rd,
        Err(_) => return vec![],
    };
    let mut entries: Vec<TentEntry> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            let name = e.file_name();
            !name.to_string_lossy().starts_with('.')
        })
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let date = name
                .get(..8)
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y%m%d").ok());
            let is_keep = e.path().join(".tent-keep").exists();
            TentEntry {
                name,
                path: e.path(),
                date,
                is_keep,
            }
        })
        .collect();
    entries.sort_by(|a, b| b.name.cmp(&a.name));
    entries
}

fn cmd_new(name: &str) -> Result<()> {
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        bail!("invalid name: {}", name);
    }
    let root = tent_root();
    fs::create_dir_all(&root)?;
    let today = Local::now().format("%Y%m%d");
    let dirname = format!("{}-{}", today, name);
    let path = root.join(&dirname);
    fs::create_dir_all(&path)?;
    println!("{}", path.display());
    eprintln!("⛺ {}", dirname);
    Ok(())
}

fn cmd_ls(keyword: Option<&str>) -> Result<()> {
    let entries = list_tents();
    if entries.is_empty() {
        eprintln!("No tents yet. Create one with: tent new <name>");
        return Ok(());
    }
    for e in &entries {
        if let Some(kw) = keyword {
            if !e.name.to_lowercase().contains(&kw.to_lowercase()) {
                continue;
            }
        }
        let icon = if e.is_keep { "📌" } else { "  " };
        println!("{} {}", icon, e.name);
    }
    Ok(())
}

fn cmd_open(keyword: Option<&str>) -> Result<()> {
    let entries = list_tents();
    if entries.is_empty() {
        bail!("no tents found");
    }

    let input: String = entries
        .iter()
        .map(|e| {
            let marker = if e.is_keep { "📌" } else { "  " };
            format!("{} {}", marker, e.name)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut child = process::Command::new("fzf")
        .args([
            "--ansi",
            "--prompt",
            "tent> ",
            "--query",
            keyword.unwrap_or(""),
        ])
        .stdin(process::Stdio::piped())
        .stdout(process::Stdio::piped())
        .stderr(process::Stdio::inherit())
        .spawn()
        .context("fzf not found — install with: brew install fzf")?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }

    let output = child.wait_with_output()?;
    if !output.status.success() {
        process::exit(130);
    }

    let line = String::from_utf8(output.stdout)?;
    let name = line.split_whitespace().last().unwrap_or("").trim();
    if name.is_empty() {
        process::exit(1);
    }

    let path = tent_root().join(name);
    if !path.exists() {
        bail!("tent not found: {}", name);
    }
    println!("{}", path.display());
    Ok(())
}

fn find_current_tent() -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    let root = tent_root();
    if !cwd.starts_with(&root) {
        bail!("not inside a tent ({})", root.display());
    }
    let relative = cwd.strip_prefix(&root)?;
    let tent_component = relative
        .components()
        .next()
        .ok_or_else(|| anyhow::anyhow!("at tent root, not inside a tent"))?;
    Ok(root.join(tent_component))
}

fn cmd_keep() -> Result<()> {
    let tent_dir = find_current_tent()?;
    let marker = tent_dir.join(".tent-keep");
    if marker.exists() {
        eprintln!(
            "📌 already kept: {}",
            tent_dir.file_name().unwrap().to_string_lossy()
        );
        return Ok(());
    }
    fs::write(&marker, "")?;
    eprintln!("📌 {}", tent_dir.file_name().unwrap().to_string_lossy());
    Ok(())
}

fn cmd_land(name: Option<&str>) -> Result<()> {
    let tent_dir = find_current_tent()?;
    let tent_name = tent_dir.file_name().unwrap().to_string_lossy().to_string();
    let default_name = tent_name
        .get(9..) // skip "YYYYMMDD-"
        .unwrap_or(&tent_name)
        .to_string();
    let project_name = name.unwrap_or(&default_name);

    let home = std::env::var("HOME")?;
    let dest = PathBuf::from(&home).join("projects").join(project_name);
    if dest.exists() {
        bail!("already exists: {}", dest.display());
    }

    fs::create_dir_all(dest.parent().unwrap())?;

    if !tent_dir.join(".git").exists() {
        let _ = process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&tent_dir)
            .stdout(process::Stdio::null())
            .stderr(process::Stdio::null())
            .status();
        let _ = process::Command::new("git")
            .args(["add", "-A"])
            .current_dir(&tent_dir)
            .stdout(process::Stdio::null())
            .status();
        let _ = process::Command::new("git")
            .args(["commit", "-q", "-m", "init", "--allow-empty"])
            .current_dir(&tent_dir)
            .stdout(process::Stdio::null())
            .stderr(process::Stdio::null())
            .status();
    }

    fs::rename(&tent_dir, &dest)?;
    println!("{}", dest.display());
    eprintln!("🏠 {} → {}", tent_name, dest.display());
    Ok(())
}

fn cmd_cleanup(days: i64, force: bool) -> Result<()> {
    let cutoff = Local::now().date_naive() - chrono::Duration::days(days);
    let entries = list_tents();
    let mut to_delete: Vec<&PathBuf> = vec![];

    for e in &entries {
        let date = match e.date {
            Some(d) if d <= cutoff => d,
            _ => continue,
        };
        let _ = date;
        if e.is_keep {
            eprintln!("  📌 skip   {}", e.name);
        } else {
            let verb = if force { "delete" } else { "would delete" };
            eprintln!("  🗑  {}  {}", verb, e.name);
            to_delete.push(&e.path);
        }
    }

    if to_delete.is_empty() {
        eprintln!("Nothing to clean up.");
        return Ok(());
    }

    if force {
        for p in &to_delete {
            fs::remove_dir_all(p)?;
        }
        eprintln!("\nDeleted {} tent(s).", to_delete.len());
    } else {
        eprintln!(
            "\nDry run. Add --force to delete {} tent(s).",
            to_delete.len()
        );
    }
    Ok(())
}

fn cmd_init(shell: &str) -> Result<()> {
    match shell {
        "zsh" | "bash" => {
            print!(
                r#"# tent shell integration
tent() {{
  case "$1" in
    new|open|land)
      local dir
      dir=$(command tent "$@") || return $?
      cd "$dir" ;;
    *) command tent "$@" ;;
  esac
}}
tc() {{ tent new "$@" && cursor . ; }}
tcc() {{ tent new "$@" && claude ; }}
toc() {{ tent open "$@" && cursor . ; }}
tocc() {{ tent open "$@" && claude ; }}
"#
            );
        }
        "fish" => {
            print!(
                r#"# tent shell integration
function tent --wraps='command tent'
  switch $argv[1]
    case new open land
      set -l dir (command tent $argv) ; or return $status
      cd "$dir"
    case '*'
      command tent $argv
  end
end
function tc; tent new $argv; and cursor .; end
function tcc; tent new $argv; and claude; end
function toc; tent open $argv; and cursor .; end
function tocc; tent open $argv; and claude; end
"#
            );
        }
        _ => bail!("unsupported shell: {} (try zsh, bash, or fish)", shell),
    }
    Ok(())
}

#[cfg(feature = "man")]
fn cmd_man() -> Result<()> {
    use clap::CommandFactory;
    let cmd = Cli::command();
    let man = clap_mangen::Man::new(cmd);
    let mut buf = Vec::new();
    man.render(&mut buf)?;
    std::io::stdout().write_all(&buf)?;
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let result = match &cli.command {
        Commands::New { name } => cmd_new(name),
        Commands::Ls { keyword } => cmd_ls(keyword.as_deref()),
        Commands::Open { keyword } => cmd_open(keyword.as_deref()),
        Commands::Keep => cmd_keep(),
        Commands::Land { name } => cmd_land(name.as_deref()),
        Commands::Cleanup { days, force } => cmd_cleanup(*days, *force),
        Commands::Init { shell } => cmd_init(shell),
        #[cfg(feature = "man")]
        Commands::Man => cmd_man(),
    };
    if let Err(e) = result {
        eprintln!("tent: {}", e);
        process::exit(1);
    }
}
