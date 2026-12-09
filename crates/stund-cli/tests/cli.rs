//! End-to-end tests of the `stund` binary. Every test has its own temporary
//! database and runs with `TZ=UTC`, and tests that check dates pass them
//! explicitly, so nothing depends on today's date or the machine's time zone.

use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

const HEADER: &str = "Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning";

/// A temporary directory with a database that `stund` commands run against.
struct Sandbox {
    dir: TempDir,
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Sandbox {
    fn new() -> Sandbox {
        Sandbox {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn db_path(&self) -> PathBuf {
        self.path().join("test.sqlite3")
    }

    fn run(&self, args: &[&str]) -> Run {
        let output: Output = assert_cmd::cargo::cargo_bin_cmd!("stund")
            .arg("--db")
            .arg(self.db_path())
            .args(args)
            .env("TZ", "UTC")
            .env_remove("STUND_DB")
            .current_dir(self.path())
            .output()
            .unwrap();
        Run {
            code: output.status.code().unwrap(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    /// Runs a command that must succeed and returns its standard output.
    fn ok(&self, args: &[&str]) -> String {
        let run = self.run(args);
        assert_eq!(run.code, 0, "{args:?} failed: {}", run.stderr);
        assert_eq!(run.stderr, "", "{args:?} wrote to stderr");
        run.stdout
    }

    /// Runs a command that must fail with exit code 1 and returns its message.
    fn error(&self, args: &[&str]) -> String {
        let run = self.run(args);
        assert_eq!(run.code, 1, "{args:?}: {}{}", run.stdout, run.stderr);
        assert_eq!(run.stdout, "", "{args:?} wrote to stdout");
        run.stderr
    }

    /// A sandbox with the client `Acme AB` and its project `Webshop`.
    fn with_webshop() -> Sandbox {
        let sandbox = Sandbox::new();
        sandbox.ok(&["client", "add", "Acme AB"]);
        sandbox.ok(&["project", "add", "Acme AB", "Webshop"]);
        sandbox
    }
}

#[test]
fn status_on_a_fresh_database() {
    let sandbox = Sandbox::new();
    assert_eq!(sandbox.ok(&["status"]), "No timer running.\n");
    assert!(sandbox.db_path().exists());
}

#[test]
fn without_a_command_the_version_and_database_path_are_printed() {
    let sandbox = Sandbox::new();
    let output = sandbox.ok(&[]);
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[0], format!("stund {}", env!("CARGO_PKG_VERSION")));
    assert_eq!(
        lines[1],
        format!("Database: {}", sandbox.db_path().display())
    );

    let version = sandbox.ok(&["--version"]);
    assert_eq!(version, format!("stund {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn the_database_location_can_come_from_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("from-env.sqlite3");
    let output = assert_cmd::cargo::cargo_bin_cmd!("stund")
        .env("STUND_DB", &path)
        .env("TZ", "UTC")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(&format!("Database: {}", path.display())));
    assert!(path.exists());
}

#[test]
fn a_timer_can_be_started_and_stopped() {
    let sandbox = Sandbox::new();
    assert_eq!(
        sandbox.ok(&["client", "add", "Acme AB"]),
        "Added client Acme AB\n"
    );
    assert_eq!(
        sandbox.ok(&["project", "add", "acme ab", "Webshop"]),
        "Added project Acme AB / Webshop\n"
    );

    let started = sandbox.ok(&[
        "start", "-p", "webshop", "-t", "PROJ-123", "Did", "some", "work",
    ]);
    assert_eq!(
        started,
        "Started — Acme AB / Webshop · Programmering · PROJ-123 · Did some work\n"
    );

    let status = sandbox.ok(&["status"]);
    assert!(status.starts_with("Running 0:00:0"), "{status}");
    assert!(
        status
            .trim_end()
            .ends_with(" — Acme AB / Webshop · Programmering · PROJ-123 · Did some work"),
        "{status}"
    );

    let stopped = sandbox.ok(&["stop"]);
    assert!(stopped.starts_with("Stopped 0:00:0"), "{stopped}");
    assert!(stopped.contains("Acme AB / Webshop"), "{stopped}");

    assert_eq!(sandbox.ok(&["status"]), "No timer running.\n");
    assert_eq!(sandbox.ok(&["stop"]), "No timer running.\n");
}

#[test]
fn starting_again_reports_the_timer_that_was_stopped() {
    let sandbox = Sandbox::with_webshop();
    sandbox.ok(&["start", "first"]);
    let output = sandbox.ok(&["start", "-p", "Webshop", "-a", "möte", "second"]);
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 2, "{output}");
    assert!(lines[0].starts_with("Stopped 0:00:0"), "{output}");
    assert!(lines[0].ends_with(" — Programmering · first"), "{output}");
    assert_eq!(lines[1], "Started — Acme AB / Webshop · Möte · second");
}

#[test]
fn an_unclassified_timer_shows_only_the_time() {
    let sandbox = Sandbox::new();
    sandbox.ok(&["activities"]);
    // Without a default activity and without arguments there is nothing to describe.
    let db = stund_core::Db::open(&sandbox.db_path()).unwrap();
    db.delete_setting("default_activity_id").unwrap();
    drop(db);

    assert_eq!(sandbox.ok(&["start"]), "Started\n");
    let status = sandbox.ok(&["status"]);
    assert!(status.starts_with("Running 0:00:0"), "{status}");
    assert!(!status.contains('—'), "{status}");
}

#[test]
fn starting_with_an_unknown_project_fails() {
    let sandbox = Sandbox::with_webshop();
    assert_eq!(
        sandbox.error(&["start", "-p", "Nope", "work"]),
        "error: No project named \"Nope\".\n"
    );
    assert_eq!(
        sandbox.error(&["start", "-a", "Nope", "work"]),
        "error: No activity named \"Nope\".\n"
    );
    assert_eq!(sandbox.ok(&["status"]), "No timer running.\n");
}

#[test]
fn an_ambiguous_project_name_needs_the_client() {
    let sandbox = Sandbox::with_webshop();
    sandbox.ok(&["client", "add", "Beta AB"]);
    sandbox.ok(&["project", "add", "Beta AB", "Webshop"]);

    assert_eq!(
        sandbox.error(&["start", "-p", "Webshop", "work"]),
        "error: Several clients have a project named \"Webshop\": Acme AB, Beta AB. Add --client.\n"
    );
    assert_eq!(
        sandbox.ok(&["start", "-p", "Webshop", "-c", "beta ab", "work"]),
        "Started — Beta AB / Webshop · Programmering · work\n"
    );
    assert_eq!(
        sandbox.error(&["start", "-p", "Webshop", "-c", "Gamma", "work"]),
        "error: No client named \"Gamma\".\n"
    );
    sandbox.ok(&["client", "add", "Gamma"]);
    sandbox.ok(&["project", "add", "Gamma", "Other"]);
    assert_eq!(
        sandbox.error(&["start", "-p", "Webshop", "-c", "Gamma", "work"]),
        "error: Gamma has no project named \"Webshop\".\n"
    );
}

#[test]
fn client_without_project_is_a_usage_error() {
    let sandbox = Sandbox::with_webshop();
    let run = sandbox.run(&["start", "-c", "Acme AB", "work"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
}

#[test]
fn add_needs_exactly_one_of_end_and_duration() {
    let sandbox = Sandbox::with_webshop();
    let both = sandbox.run(&[
        "add",
        "-d",
        "2026-12-08",
        "-s",
        "9",
        "-e",
        "10",
        "--duration",
        "1h",
        "work",
    ]);
    assert_eq!(both.code, 2, "{}", both.stderr);
    let neither = sandbox.run(&["add", "-d", "2026-12-08", "-s", "9", "work"]);
    assert_eq!(neither.code, 2, "{}", neither.stderr);
    let no_start = sandbox.run(&["add", "-d", "2026-12-08", "-e", "10", "work"]);
    assert_eq!(no_start.code, 2, "{}", no_start.stderr);
    let bad_date = sandbox.run(&["add", "-d", "8/12", "-s", "9", "-e", "10", "work"]);
    assert_eq!(bad_date.code, 2, "{}", bad_date.stderr);
}

#[test]
fn an_added_entry_is_exported() {
    let sandbox = Sandbox::with_webshop();
    assert_eq!(
        sandbox.ok(&[
            "add",
            "-d",
            "2026-12-08",
            "-s",
            "9",
            "-e",
            "1030",
            "-p",
            "Webshop",
            "Did",
            "some",
            "work",
        ]),
        "Added 2026-12-08 09:00–10:30 (1:30) — Acme AB / Webshop · Programmering · Did some work\n"
    );

    let run = sandbox.run(&["export", "-s", "2026-12-08", "-e", "2026-12-08", "-o", "-"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        format!("{HEADER}\n2026-12-08,Normal,1.5,Acme AB,Webshop,Programmering,,Did some work\n")
    );
    // With `-o -` the summary goes to stderr so the CSV stays clean.
    assert_eq!(
        run.stderr,
        "Exported 1 entry, 1.5 hours (tracked 1:30) → stdout\n"
    );
}

#[test]
fn add_accepts_a_duration_and_the_pipe_shorthand() {
    let sandbox = Sandbox::with_webshop();
    assert_eq!(
        sandbox.ok(&[
            "add",
            "-d",
            "2026-12-08",
            "-s",
            "13.15",
            "--duration",
            "1,5",
            "-p",
            "Webshop",
            "-a",
            "Möte",
            "OPS-9 | Planning",
        ]),
        "Added 2026-12-08 13:15–14:45 (1:30) — Acme AB / Webshop · Möte · OPS-9 · Planning\n"
    );
    // An end before the start is on the next day.
    assert_eq!(
        sandbox.ok(&["add", "-d", "2026-12-08", "-s", "23", "-e", "1", "Night"]),
        "Added 2026-12-08 23:00–01:00 (2:00) — Programmering · Night\n"
    );
}

#[test]
fn add_reports_unreadable_input() {
    let sandbox = Sandbox::with_webshop();
    assert_eq!(
        sandbox.error(&["add", "-d", "2026-12-08", "-s", "25:00", "-e", "10", "x"]),
        "error: Could not read \"25:00\" as a time. Try 9, 930 or 09:30.\n"
    );
    assert_eq!(
        sandbox.error(&[
            "add",
            "-d",
            "2026-12-08",
            "-s",
            "9",
            "--duration",
            "abc",
            "x"
        ]),
        "error: Could not read \"abc\" as a duration. Try 1:30, 1.5 or 1h 30m.\n"
    );
    assert_eq!(
        sandbox.error(&["add", "-d", "2026-12-08", "-s", "9", "-e", "9", "x"]),
        "error: Start and end are the same.\n"
    );
}

#[test]
fn export_writes_a_file_and_names_the_row_count() {
    let sandbox = Sandbox::with_webshop();
    for (start, end) in [("8", "12"), ("13", "1640")] {
        sandbox.ok(&[
            "add",
            "-d",
            "2026-12-08",
            "-s",
            start,
            "-e",
            end,
            "-p",
            "Webshop",
            "work",
        ]);
    }

    let summary = sandbox.ok(&[
        "export",
        "-s",
        "2026-12-08",
        "-e",
        "2026-12-08",
        "-o",
        "out.csv",
    ]);
    assert_eq!(
        summary,
        "Exported 2 entries, 8 hours (tracked 7:40) → out.csv\n"
    );
    let file = std::fs::read_to_string(sandbox.path().join("out.csv")).unwrap();
    assert_eq!(
        file,
        format!(
            "{HEADER}\n\
             2026-12-08,Normal,4,Acme AB,Webshop,Programmering,,work\n\
             2026-12-08,Normal,4,Acme AB,Webshop,Programmering,,work\n"
        )
    );

    // Without -o the file is time-entries.csv in the current directory.
    let default = sandbox.ok(&["export", "-s", "2026-12-08", "-e", "2026-12-08"]);
    assert!(default.ends_with("→ time-entries.csv\n"), "{default}");
    assert!(sandbox.path().join("time-entries.csv").exists());
}

#[test]
fn entries_without_a_project_are_skipped_but_not_an_error() {
    let sandbox = Sandbox::with_webshop();
    sandbox.ok(&[
        "add",
        "-d",
        "2026-12-08",
        "-s",
        "15",
        "-e",
        "1545",
        "Unsorted",
    ]);

    let run = sandbox.run(&["export", "-s", "2026-12-08", "-e", "2026-12-08", "-o", "-"]);
    assert_eq!(run.code, 0);
    assert_eq!(run.stdout, format!("{HEADER}\n"));
    assert_eq!(
        run.stderr,
        "Exported 0 entries, 0 hours (tracked 0:00) → stdout\n\
         Skipped 1 entry:\n  2026-12-08 15:00–15:45  no project  Unsorted\n"
    );
}

#[test]
fn export_rejects_a_backwards_range() {
    let sandbox = Sandbox::new();
    assert_eq!(
        sandbox.error(&["export", "-s", "2026-12-09", "-e", "2026-12-08", "-o", "-"]),
        "error: The start date must not be after the end date.\n"
    );
}

#[test]
fn list_groups_entries_by_day() {
    let sandbox = Sandbox::with_webshop();
    sandbox.ok(&[
        "add",
        "-d",
        "2026-12-08",
        "-s",
        "9",
        "-e",
        "1020",
        "-p",
        "Webshop",
        "-t",
        "PROJ-123",
        "Did some work",
    ]);
    sandbox.ok(&[
        "add",
        "-d",
        "2026-12-08",
        "-s",
        "13",
        "-e",
        "15",
        "-p",
        "Webshop",
        "-a",
        "Möte",
        "Standup, planning",
    ]);
    sandbox.ok(&["add", "-d", "2026-12-07", "-s", "8", "-e", "12", "Unsorted"]);

    assert_eq!(
        sandbox.ok(&["list", "-s", "2026-12-07", "-e", "2026-12-08"]),
        "\
Tue 2026-12-08                                   3:20
  09:00–10:20   1:20  Acme AB / Webshop · Programmering · PROJ-123 · Did some work
  13:00–15:00   2:00  Acme AB / Webshop · Möte · Standup, planning
Mon 2026-12-07                                   4:00
  08:00–12:00   4:00  (no project) · Programmering · Unsorted
Total                                            7:20
"
    );
    assert_eq!(
        sandbox.ok(&["list", "-s", "2026-11-01", "-e", "2026-11-02"]),
        "Total                                            0:00\n"
    );
}

#[test]
fn catalog_commands_list_what_was_added() {
    let sandbox = Sandbox::with_webshop();
    sandbox.ok(&["client", "add", "beta"]);
    sandbox.ok(&["project", "add", "beta", "Intranät"]);
    sandbox.ok(&["project", "add", "Acme AB", "App"]);
    assert_eq!(
        sandbox.ok(&["activity", "add", "Design"]),
        "Added activity Design\n"
    );

    assert_eq!(sandbox.ok(&["clients"]), "Acme AB\nbeta\n");
    assert_eq!(
        sandbox.ok(&["projects"]),
        "Acme AB / App\nAcme AB / Webshop\nbeta / Intranät\n"
    );
    assert_eq!(
        sandbox.ok(&["activities"]),
        "  Design\n  Möte\n* Programmering\n"
    );

    assert_eq!(
        sandbox.error(&["client", "add", "ACME AB"]),
        "error: A client named \"ACME AB\" already exists.\n"
    );
    assert_eq!(
        sandbox.error(&["project", "add", "Nobody", "X"]),
        "error: No client named \"Nobody\".\n"
    );
    assert_eq!(
        sandbox.error(&["activity", "add", "  "]),
        "error: Activity name cannot be empty.\n"
    );
}

#[test]
fn help_is_available_for_every_command() {
    let sandbox = Sandbox::new();
    let help = sandbox.ok(&["--help"]);
    for command in [
        "status",
        "start",
        "stop",
        "add",
        "list",
        "export",
        "clients",
        "client",
        "projects",
        "project",
        "activities",
        "activity",
    ] {
        assert!(help.contains(command), "--help does not mention {command}");
        let text = sandbox.ok(&[command, "--help"]);
        assert!(text.contains("Usage: stund"), "{command} --help: {text}");
        assert!(text.contains("--db <PATH>"), "{command} --help: {text}");
    }
    for nested in ["client", "project", "activity"] {
        assert!(sandbox.ok(&[nested, "add", "--help"]).contains("<NAME>"));
    }
    // No database is created just to show help.
    assert!(!sandbox.db_path().exists());
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    let sandbox = Sandbox::new();
    assert_eq!(sandbox.run(&["frobnicate"]).code, 2);
}
