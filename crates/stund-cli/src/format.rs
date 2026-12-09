//! Text formatting for the command-line output. No rules live here: times,
//! durations and totals are computed by `stund-core`.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use stund_core::export::format_half_hours;
use stund_core::timeutil::{format_hm, local_date};
use stund_core::{DayGroup, EntryDetails, ExportReport, SkipReason};

/// Column at which the totals of `stund list` end.
const LIST_WIDTH: usize = 53;

/// `Client / Project · Activity · Ticket · Description`, leaving out the
/// parts the entry does not have. `no_project` stands in for a missing
/// project when given.
fn describe_with(details: &EntryDetails, no_project: Option<&str>) -> String {
    let project = match &details.project {
        Some(project) => format!("{} / {}", project.client_name, project.name),
        None => no_project.unwrap_or_default().to_owned(),
    };
    let activity = details
        .activity
        .as_ref()
        .map_or("", |activity| activity.name.as_str());
    [
        project.as_str(),
        activity,
        details.entry.ticket.as_str(),
        details.entry.description.as_str(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Describes an entry, leaving out every part it does not have.
pub fn describe(details: &EntryDetails) -> String {
    describe_with(details, None)
}

/// `Stopped 1:20:00 — Acme AB / Webshop · …`; the part after the dash is left
/// out when there is nothing to say about the entry.
pub fn with_description(lead: &str, details: &EntryDetails) -> String {
    let description = describe(details);
    if description.is_empty() {
        lead.to_owned()
    } else {
        format!("{lead} — {description}")
    }
}

/// Local time of day as `09:00`.
pub fn clock<Tz: TimeZone>(t: DateTime<Utc>, tz: &Tz) -> String {
    t.with_timezone(tz).time().format("%H:%M").to_string()
}

/// `09:00–10:20`, or `16:00–…` while the entry is running.
pub fn time_range<Tz: TimeZone>(details: &EntryDetails, tz: &Tz) -> String {
    let start = clock(details.entry.start, tz);
    match details.entry.end {
        Some(end) => format!("{start}–{}", clock(end, tz)),
        None => format!("{start}–…"),
    }
}

/// `2026-12-08`.
pub fn iso_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// `1 entry`, `23 entries`.
pub fn entry_count(count: usize) -> String {
    if count == 1 {
        "1 entry".to_owned()
    } else {
        format!("{count} entries")
    }
}

/// A label on the left and a total ending at the fixed list width.
fn total_line(label: &str, seconds: i64) -> String {
    let width = LIST_WIDTH.saturating_sub(label.chars().count());
    format!("{label}{:>width$}", format_hm(seconds))
}

/// The output of `stund list`: days newest first, the entries of a day in
/// the order they happened, and a grand total.
pub fn list<Tz: TimeZone>(groups: &[DayGroup<'_>], tz: &Tz, now: DateTime<Utc>) -> String {
    let mut lines = Vec::new();
    let mut total = 0;
    for group in groups {
        total += group.total_seconds;
        lines.push(total_line(
            &group.date.format("%a %Y-%m-%d").to_string(),
            group.total_seconds,
        ));
        for details in group.entries.iter().rev() {
            let line = format!(
                "  {:<11} {:>6}  {}",
                time_range(details, tz),
                format_hm(details.entry.duration_seconds(now)),
                describe_with(details, Some("(no project)")),
            );
            lines.push(line.trim_end().to_owned());
        }
    }
    lines.push(total_line("Total", total));
    lines.join("\n")
}

/// The summary printed after an export. `destination` is the file name, or
/// `stdout`.
pub fn export_summary<Tz: TimeZone>(report: &ExportReport, destination: &str, tz: &Tz) -> String {
    let half_hours = report.total_half_hours();
    let mut lines = vec![format!(
        "Exported {}, {} {} (tracked {}) → {destination}",
        entry_count(report.rows.len()),
        format_half_hours(half_hours),
        if half_hours == 2 { "hour" } else { "hours" },
        format_hm(report.total_seconds()),
    )];
    if !report.skipped.is_empty() {
        lines.push(format!("Skipped {}:", entry_count(report.skipped.len())));
    }
    for skipped in &report.skipped {
        let reason = match skipped.reason {
            SkipReason::NoProject => "no project",
            SkipReason::Running => "running",
        };
        let line = format!(
            "  {} {:<11}  {:<10}  {}",
            iso_date(local_date(skipped.entry.entry.start, tz)),
            time_range(&skipped.entry, tz),
            reason,
            skipped.entry.entry.description,
        );
        lines.push(line.trim_end().to_owned());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, NaiveDateTime};
    use stund_core::{Db, EntryMeta, group_by_day};

    use super::*;

    fn tz() -> FixedOffset {
        FixedOffset::east_opt(3600).unwrap()
    }

    /// An instant written as local time in the UTC+1 test time zone.
    fn local(text: &str) -> DateTime<Utc> {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M")
            .unwrap()
            .and_local_timezone(tz())
            .unwrap()
            .with_timezone(&Utc)
    }

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    struct Fixture {
        db: Db,
        webshop: i64,
        programming: i64,
        meeting: i64,
    }

    fn fixture() -> Fixture {
        let db = Db::open_in_memory().unwrap();
        let acme = db.create_client("Acme AB").unwrap();
        let webshop = db.create_project(acme.id, "Webshop", None).unwrap().id;
        let activities = db.list_activities(false).unwrap();
        let id_of = |name: &str| activities.iter().find(|a| a.name == name).unwrap().id;
        Fixture {
            programming: id_of("Programmering"),
            meeting: id_of("Möte"),
            webshop,
            db,
        }
    }

    fn meta(
        project_id: Option<i64>,
        activity_id: Option<i64>,
        ticket: &str,
        description: &str,
    ) -> EntryMeta {
        EntryMeta {
            project_id,
            activity_id,
            ticket: ticket.to_owned(),
            description: description.to_owned(),
        }
    }

    /// The entries of the example in the CLI specification, plus a running one.
    fn example() -> Fixture {
        let mut f = fixture();
        let add = |db: &Db, meta: EntryMeta, start: &str, end: &str| {
            db.create_entry(&meta, local(start), local(end)).unwrap();
        };
        add(
            &f.db,
            meta(
                Some(f.webshop),
                Some(f.programming),
                "PROJ-123",
                "Did some work",
            ),
            "2026-12-08 09:00",
            "2026-12-08 10:20",
        );
        add(
            &f.db,
            meta(Some(f.webshop), Some(f.meeting), "", "Standup, planning"),
            "2026-12-08 13:00",
            "2026-12-08 15:00",
        );
        add(
            &f.db,
            meta(None, Some(f.programming), "", "Unsorted"),
            "2026-12-07 08:00",
            "2026-12-07 12:00",
        );
        f.db.start_timer(
            &meta(Some(f.webshop), None, "", "In progress"),
            local("2026-12-08 16:00"),
        )
        .unwrap();
        f
    }

    #[test]
    fn describing_an_entry_leaves_out_missing_parts() {
        let f = fixture();
        let details = |meta: EntryMeta| {
            let entry =
                f.db.create_entry(&meta, local("2026-12-08 09:00"), local("2026-12-08 10:00"))
                    .unwrap();
            f.db.get_entry(entry.id).unwrap()
        };

        let full = details(meta(
            Some(f.webshop),
            Some(f.programming),
            "PROJ-123",
            "Did some work",
        ));
        assert_eq!(
            describe(&full),
            "Acme AB / Webshop · Programmering · PROJ-123 · Did some work"
        );
        assert_eq!(
            with_description("Stopped 1:00:00", &full),
            "Stopped 1:00:00 — Acme AB / Webshop · Programmering · PROJ-123 · Did some work"
        );

        let sparse = details(meta(None, Some(f.meeting), "", "Standup"));
        assert_eq!(describe(&sparse), "Möte · Standup");
        assert_eq!(
            describe_with(&sparse, Some("(no project)")),
            "(no project) · Möte · Standup"
        );

        let empty = details(EntryMeta::default());
        assert_eq!(describe(&empty), "");
        assert_eq!(
            with_description("Running 0:00:05", &empty),
            "Running 0:00:05"
        );
    }

    #[test]
    fn list_matches_the_specified_layout() {
        let f = example();
        let entries =
            f.db.list_entries_for_dates(date("2026-12-07"), date("2026-12-08"), &tz())
                .unwrap();
        let now = local("2026-12-08 16:42");
        let groups = group_by_day(&entries, &tz(), now);
        assert_eq!(
            list(&groups, &tz(), now),
            "\
Tue 2026-12-08                                   4:02
  09:00–10:20   1:20  Acme AB / Webshop · Programmering · PROJ-123 · Did some work
  13:00–15:00   2:00  Acme AB / Webshop · Möte · Standup, planning
  16:00–…       0:42  Acme AB / Webshop · In progress
Mon 2026-12-07                                   4:00
  08:00–12:00   4:00  (no project) · Programmering · Unsorted
Total                                            8:02"
        );
    }

    #[test]
    fn an_empty_list_is_just_the_total() {
        let now = local("2026-12-08 16:42");
        assert_eq!(
            list(&[], &tz(), now),
            "Total                                            0:00"
        );
    }

    #[test]
    fn export_summary_lists_skipped_entries() {
        let f = example();
        let report =
            f.db.build_export(date("2026-12-07"), date("2026-12-08"), &tz())
                .unwrap();
        assert_eq!(
            export_summary(&report, "time-entries.csv", &tz()),
            "\
Exported 2 entries, 3.5 hours (tracked 3:20) → time-entries.csv
Skipped 2 entries:
  2026-12-08 16:00–…      running     In progress
  2026-12-07 08:00–12:00  no project  Unsorted"
        );

        let empty =
            f.db.build_export(date("2026-11-01"), date("2026-11-02"), &tz())
                .unwrap();
        assert_eq!(
            export_summary(&empty, "stdout", &tz()),
            "Exported 0 entries, 0 hours (tracked 0:00) → stdout"
        );
    }

    #[test]
    fn counts_are_singular_for_one() {
        assert_eq!(entry_count(0), "0 entries");
        assert_eq!(entry_count(1), "1 entry");
        assert_eq!(entry_count(2), "2 entries");
    }
}
