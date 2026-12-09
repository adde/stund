//! `stund` — command-line interface to the Stund time tracker.
//!
//! This crate parses arguments and formats text. Every rule lives in
//! `stund-core`; the clock and the time zone are read here and passed in.

mod format;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::bail;
use chrono::{DateTime, Local, NaiveDate, Utc};
use clap::{ArgGroup, Args, Parser, Subcommand};
use stund_core::export::{DEFAULT_FILE_NAME, default_range, write_csv, write_csv_file};
use stund_core::timeutil::{
    add_seconds, format_hm, format_hms, local_date, local_to_utc, parse_duration,
    parse_time_of_day, resolve_manual_times,
};
use stund_core::{Db, EntryMeta, group_by_day};

#[derive(Debug, Parser)]
#[command(
    name = "stund",
    version,
    about = "Stund — a local time tracker",
    long_about = "Stund — a local time tracker.\n\n\
                  Tracks time against clients, projects and activities in a local SQLite \
                  file, and exports it as CSV in the format Tidig imports.",
    arg_required_else_help = false
)]
struct Cli {
    /// Database file. Overrides STUND_DB and the default location.
    #[arg(long, global = true, value_name = "PATH")]
    db: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the running timer.
    Status,
    /// Start a timer, stopping the running one first.
    Start(StartArgs),
    /// Stop the running timer.
    Stop,
    /// Add a finished entry.
    Add(AddArgs),
    /// List entries by day. Defaults to Monday of this week through today.
    List(RangeArgs),
    /// Export entries as CSV for Tidig. Defaults to Monday of this week through today.
    Export(ExportArgs),
    /// List clients.
    Clients,
    /// Manage clients.
    Client {
        #[command(subcommand)]
        command: ClientCommand,
    },
    /// List projects as "Client / Project".
    Projects,
    /// Manage projects.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// List activities. The default activity is marked with *.
    Activities,
    /// Manage activities.
    Activity {
        #[command(subcommand)]
        command: ActivityCommand,
    },
}

/// The classification options shared by `start` and `add`.
#[derive(Debug, Args)]
struct Classification {
    /// Project name (case-insensitive, archived projects excluded).
    #[arg(short, long, value_name = "NAME")]
    project: Option<String>,

    /// Client name, when several clients have a project of that name.
    #[arg(short, long, value_name = "NAME", requires = "project")]
    client: Option<String>,

    /// Activity name. Default: the default activity.
    #[arg(short, long, value_name = "NAME")]
    activity: Option<String>,

    /// Ticket number, e.g. PROJ-123.
    #[arg(short, long, value_name = "TICKET")]
    ticket: Option<String>,

    /// What the time was spent on. Quoting is optional.
    #[arg(value_name = "DESCRIPTION")]
    description: Vec<String>,
}

#[derive(Debug, Args)]
struct StartArgs {
    #[command(flatten)]
    classification: Classification,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("finish").required(true).args(["end", "duration"])))]
struct AddArgs {
    /// Date of the entry. Default: today.
    #[arg(short, long, value_name = "YYYY-MM-DD", value_parser = parse_date)]
    date: Option<NaiveDate>,

    /// Start time, e.g. 9, 930 or 09:30.
    #[arg(short, long, value_name = "TIME")]
    start: String,

    /// End time. An end before the start means the next day.
    #[arg(short, long, value_name = "TIME")]
    end: Option<String>,

    /// Duration instead of an end time, e.g. 1:30, 1.5 or 1h30m.
    #[arg(long, value_name = "DURATION")]
    duration: Option<String>,

    #[command(flatten)]
    classification: Classification,
}

#[derive(Debug, Args)]
struct RangeArgs {
    /// First date. Default: Monday of this week.
    #[arg(short, long, value_name = "YYYY-MM-DD", value_parser = parse_date)]
    start: Option<NaiveDate>,

    /// Last date. Default: today.
    #[arg(short, long, value_name = "YYYY-MM-DD", value_parser = parse_date)]
    end: Option<NaiveDate>,
}

#[derive(Debug, Args)]
struct ExportArgs {
    #[command(flatten)]
    range: RangeArgs,

    /// Where to write the CSV. Use - for standard output.
    #[arg(short, long, value_name = "PATH", default_value = DEFAULT_FILE_NAME)]
    output: PathBuf,
}

#[derive(Debug, Subcommand)]
enum ClientCommand {
    /// Create a client.
    Add {
        #[arg(value_name = "NAME")]
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum ProjectCommand {
    /// Create a project under an existing client.
    Add {
        #[arg(value_name = "CLIENT")]
        client: String,
        #[arg(value_name = "NAME")]
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum ActivityCommand {
    /// Create an activity.
    Add {
        #[arg(value_name = "NAME")]
        name: String,
    },
}

fn parse_date(text: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
        .map_err(|_| "expected a date like 2026-12-08".to_owned())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli, Utc::now()) {
        Ok(()) => ExitCode::SUCCESS,
        // The reader of our output went away (`stund list | head`): not an error.
        Err(error) if is_broken_pipe(&error) => ExitCode::SUCCESS,
        Err(error) => {
            // Ignore a failure to print: there is nowhere left to report it.
            let _ = writeln!(std::io::stderr(), "error: {error}");
            ExitCode::from(1)
        }
    }
}

fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::BrokenPipe)
}

fn run(cli: Cli, now: DateTime<Utc>) -> anyhow::Result<()> {
    let path = match cli.db {
        Some(path) => path,
        None => stund_core::default_db_path()?,
    };
    let mut db = Db::open(&path)?;
    let tz = Local;
    let today = local_date(now, &tz);
    let mut out = std::io::stdout().lock();

    let Some(command) = cli.command else {
        writeln!(out, "stund {}", env!("CARGO_PKG_VERSION"))?;
        writeln!(out, "Database: {}", path.display())?;
        writeln!(out, "Run `stund --help` for the list of commands.")?;
        return Ok(());
    };

    match command {
        Command::Status => match db.running_entry()? {
            Some(running) => {
                let elapsed = format_hms(running.entry.duration_seconds(now));
                writeln!(
                    out,
                    "{}",
                    format::with_description(&format!("Running {elapsed}"), &running)
                )?;
            }
            None => writeln!(out, "No timer running.")?,
        },

        Command::Start(args) => {
            let meta = resolve_meta(&db, args.classification)?;
            let previous = db.running_entry()?;
            let started = db.start_timer(&meta, now)?;
            if let Some(previous) = previous {
                print_stopped(&mut out, &db, previous.entry.id, now)?;
            }
            let started = db.get_entry(started.id)?;
            writeln!(out, "{}", format::with_description("Started", &started))?;
        }

        Command::Stop => match db.stop_timer(now)? {
            Some(stopped) => print_stopped(&mut out, &db, stopped.id, now)?,
            None => writeln!(out, "No timer running.")?,
        },

        Command::Add(args) => {
            let date = args.date.unwrap_or(today);
            let start_time = parse_time_of_day(&args.start)?;
            let (start, end) = match (&args.end, &args.duration) {
                (Some(end), _) => {
                    resolve_manual_times(date, start_time, parse_time_of_day(end)?, &tz)?
                }
                (None, Some(duration)) => {
                    let start = local_to_utc(date, start_time, &tz)?;
                    (start, add_seconds(start, parse_duration(duration)?)?)
                }
                (None, None) => bail!("Give either --end or --duration."),
            };
            let meta = resolve_meta(&db, args.classification)?;
            let added = db.get_entry(db.create_entry(&meta, start, end)?.id)?;
            let lead = format!(
                "Added {} {} ({})",
                format::iso_date(local_date(added.entry.start, &tz)),
                format::time_range(&added, &tz),
                format_hm(added.entry.duration_seconds(now)),
            );
            writeln!(out, "{}", format::with_description(&lead, &added))?;
        }

        Command::List(range) => {
            let (first, last) = resolve_range(&range, today);
            let entries = db.list_entries_for_dates(first, last, &tz)?;
            let groups = group_by_day(&entries, &tz, now);
            writeln!(out, "{}", format::list(&groups, &tz, now))?;
        }

        Command::Export(args) => {
            let (first, last) = resolve_range(&args.range, today);
            let report = db.build_export(first, last, &tz)?;
            if args.output.as_os_str() == "-" {
                write_csv(&report.rows, &mut out)?;
                let summary = format::export_summary(&report, "stdout", &tz);
                writeln!(std::io::stderr(), "{summary}")?;
            } else {
                write_csv_file(&report.rows, &args.output)?;
                let destination = args.output.display().to_string();
                writeln!(
                    out,
                    "{}",
                    format::export_summary(&report, &destination, &tz)
                )?;
            }
        }

        Command::Clients => {
            for client in db.list_clients(false)? {
                writeln!(out, "{}", client.name)?;
            }
        }

        Command::Client {
            command: ClientCommand::Add { name },
        } => {
            let client = db.create_client(&name)?;
            writeln!(out, "Added client {}", client.name)?;
        }

        Command::Projects => {
            for group in db.project_tree(false)? {
                for project in &group.projects {
                    writeln!(out, "{} / {}", group.client.name, project.name)?;
                }
            }
        }

        Command::Project {
            command: ProjectCommand::Add { client, name },
        } => {
            let Some(client) = db
                .list_clients(true)?
                .into_iter()
                .find(|candidate| same_name(&candidate.name, &client))
            else {
                bail!("No client named \"{}\".", client.trim());
            };
            let project = db.create_project(client.id, &name, None)?;
            writeln!(out, "Added project {} / {}", client.name, project.name)?;
        }

        Command::Activities => {
            let default_id = db.default_activity()?.map(|activity| activity.id);
            for activity in db.list_activities(false)? {
                let marker = if Some(activity.id) == default_id {
                    '*'
                } else {
                    ' '
                };
                writeln!(out, "{marker} {}", activity.name)?;
            }
        }

        Command::Activity {
            command: ActivityCommand::Add { name },
        } => {
            let activity = db.create_activity(&name)?;
            writeln!(out, "Added activity {}", activity.name)?;
        }
    }
    Ok(())
}

/// Prints `Stopped 1:20:00 — …` for an entry that has just been stopped.
fn print_stopped(out: &mut impl Write, db: &Db, id: i64, now: DateTime<Utc>) -> anyhow::Result<()> {
    let stopped = db.get_entry(id)?;
    let lead = format!(
        "Stopped {}",
        format_hms(stopped.entry.duration_seconds(now))
    );
    writeln!(out, "{}", format::with_description(&lead, &stopped))?;
    Ok(())
}

/// The dates given on the command line, with the default range filling in.
fn resolve_range(range: &RangeArgs, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let (monday, today) = default_range(today);
    (range.start.unwrap_or(monday), range.end.unwrap_or(today))
}

/// Whether a name typed on the command line refers to a stored name.
fn same_name(stored: &str, typed: &str) -> bool {
    stored.to_lowercase() == typed.trim().to_lowercase()
}

/// Turns the names given on the command line into ids.
fn resolve_meta(db: &Db, args: Classification) -> anyhow::Result<EntryMeta> {
    let project_id = match &args.project {
        Some(name) => Some(find_project(db, name, args.client.as_deref())?),
        None => None,
    };

    let activity_id = match &args.activity {
        Some(name) => {
            let Some(activity) = db
                .list_activities(false)?
                .into_iter()
                .find(|candidate| same_name(&candidate.name, name))
            else {
                bail!("No activity named \"{}\".", name.trim());
            };
            Some(activity.id)
        }
        // An archived default is not handed out to new entries.
        None => db
            .default_activity()?
            .filter(|activity| !activity.archived)
            .map(|activity| activity.id),
    };

    Ok(EntryMeta {
        project_id,
        activity_id,
        ticket: args.ticket.unwrap_or_default(),
        description: args.description.join(" "),
    })
}

/// Finds the one non-archived project with this name, optionally within one
/// client.
fn find_project(db: &Db, name: &str, client: Option<&str>) -> anyhow::Result<i64> {
    let name = name.trim();
    let tree = db.project_tree(false)?;

    if let Some(client) = client
        && !tree
            .iter()
            .any(|group| same_name(&group.client.name, client))
    {
        bail!("No client named \"{}\".", client.trim());
    }

    let matches: Vec<(&str, i64)> = tree
        .iter()
        .filter(|group| client.is_none_or(|client| same_name(&group.client.name, client)))
        .flat_map(|group| {
            group
                .projects
                .iter()
                .filter(|project| same_name(&project.name, name))
                .map(|project| (group.client.name.as_str(), project.id))
        })
        .collect();

    match matches.as_slice() {
        [(_, id)] => Ok(*id),
        [] => match client {
            Some(client) => bail!("{} has no project named \"{name}\".", client.trim()),
            None => bail!("No project named \"{name}\"."),
        },
        several => {
            let clients: Vec<&str> = several.iter().map(|(client, _)| *client).collect();
            bail!(
                "Several clients have a project named \"{name}\": {}. Add --client.",
                clients.join(", ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn the_argument_definitions_are_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn dates_are_read_strictly() {
        assert_eq!(
            parse_date("2026-12-08"),
            Ok(NaiveDate::from_ymd_opt(2026, 12, 8).unwrap())
        );
        for bad in ["2026-13-01", "08/12/2026", "today", ""] {
            assert!(parse_date(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_range_defaults_to_monday_through_today() {
        let date = |text: &str| -> NaiveDate { text.parse().unwrap() };
        let today = date("2026-12-09");
        let range = |start: Option<&str>, end: Option<&str>| RangeArgs {
            start: start.map(date),
            end: end.map(date),
        };
        assert_eq!(
            resolve_range(&range(None, None), today),
            (date("2026-12-07"), today)
        );
        assert_eq!(
            resolve_range(&range(Some("2026-11-01"), None), today),
            (date("2026-11-01"), today)
        );
        assert_eq!(
            resolve_range(&range(None, Some("2026-12-08")), today),
            (date("2026-12-07"), date("2026-12-08"))
        );
    }
}
