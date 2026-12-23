use clap::{Parser, Subcommand, ValueEnum};
use spool::{Harness, inspect};
use std::{
    fs::File,
    io::{self, BufReader, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[command(subcommand)]
    command: Command,
    /// Override format detection
    #[arg(long, global = true)]
    harness: Option<Harness>,
}

#[derive(Subcommand)]
enum Command {
    /// Discover JSONL files under a directory
    Sessions { directory: PathBuf },
    /// Count records, messages and tool activity
    Show { file: PathBuf },
    /// Print events in file order
    Timeline { file: PathBuf },
    /// Print tool calls and results
    Tools { file: PathBuf },
    /// Emit normalized events including the original records
    Export {
        file: PathBuf,
        #[arg(long, value_enum, default_value = "jsonl")]
        format: Format,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Jsonl,
    Markdown,
}

fn discover(dir: &std::path::Path, out: &mut impl Write) -> io::Result<()> {
    for item in dir.read_dir()? {
        let entry = item?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            discover(&path, out)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "jsonl") {
            writeln!(out, "{}", path.display())?;
        }
    }
    Ok(())
}

fn run(args: Args) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let file = match &args.command {
        Command::Sessions { directory } => {
            discover(directory, &mut out)?;
            return out.flush();
        }
        Command::Show { file }
        | Command::Timeline { file }
        | Command::Tools { file }
        | Command::Export { file, .. } => file,
    };
    let input = File::open(file)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", file.display())))?;
    let stats = inspect(BufReader::new(input), args.harness, |event| {
        match args.command {
            Command::Show { .. } => Ok(()),
            Command::Export {
                format: Format::Jsonl,
                ..
            } => {
                serde_json::to_writer(&mut out, &event)?;
                writeln!(out)
            }
            Command::Export {
                format: Format::Markdown,
                ..
            } => writeln!(
                out,
                "## {} · {}\n\n{}\n",
                event.line, event.kind, event.text
            ),
            Command::Tools { .. } if !event.kind.starts_with("tool_") => Ok(()),
            _ => writeln!(
                out,
                "{}\t{}\t{}\t{}\t{}",
                event.line,
                event.timestamp.escape_debug(),
                event.kind.escape_debug(),
                event.call_id.escape_debug(),
                event.text.escape_debug()
            ),
        }
    })?;
    if matches!(args.command, Command::Show { .. }) {
        writeln!(
            out,
            "{}\nrecords: {}\nmessages: {}\ntool calls: {}\ntool results: {}",
            stats.harness, stats.records, stats.messages, stats.calls, stats.results
        )?;
    }
    out.flush()
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("spool: {e}");
            ExitCode::FAILURE
        }
    }
}
