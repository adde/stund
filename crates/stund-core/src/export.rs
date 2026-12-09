//! CSV export in the format written by [ttsync](https://github.com/adde/ttsync),
//! so the file imports into Tidig unchanged.
//!
//! The file is UTF-8 without a byte-order mark, comma-separated, with a
//! header line, one line per entry and `\n` after every line. Quoting mirrors
//! Go's `encoding/csv`, which ttsync uses; that is why the writer is written
//! by hand instead of using the `csv` crate.

use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{Datelike, Days, Months, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::EntryDetails;
use crate::timeutil::{local_date, week_start};

pub const CSV_HEADER: [&str; 8] = [
    "Datum",
    "Artikel",
    "Tid (timmar)",
    "Kund",
    "Projekt",
    "Aktivitet",
    "Ärendenummer",
    "Beskrivning",
];
/// The `Artikel` column is always this.
pub const ARTICLE: &str = "Normal";
/// Exported for an entry without an activity when no default activity is set.
pub const FALLBACK_ACTIVITY: &str = "Programmering";
pub const DEFAULT_FILE_NAME: &str = "time-entries.csv";

/// Number of half hours, rounded up. Precondition: `seconds >= 0`.
pub fn round_up_half_hours(seconds: i64) -> i64 {
    (seconds + 1799) / 1800
}

/// Half hours as hours, without decimals when whole: 3 → `1.5`, 4 → `2`, 0 → `0`.
pub fn format_half_hours(half_hours: i64) -> String {
    if half_hours % 2 == 0 {
        (half_hours / 2).to_string()
    } else {
        format!("{}.5", half_hours / 2)
    }
}

/// One line of the export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRow {
    pub entry_id: i64,
    /// Local calendar date of the entry's start.
    pub date: NaiveDate,
    /// Actual tracked time.
    pub seconds: i64,
    /// Tracked time rounded up to half hours.
    pub half_hours: i64,
    pub client: String,
    pub project: String,
    pub activity: String,
    pub ticket: String,
    pub description: String,
}

impl ExportRow {
    /// The eight CSV fields in column order.
    pub fn fields(&self) -> [String; 8] {
        [
            self.date.format("%Y-%m-%d").to_string(),
            ARTICLE.to_owned(),
            format_half_hours(self.half_hours),
            self.client.clone(),
            self.project.clone(),
            self.activity.clone(),
            self.ticket.clone(),
            self.description.clone(),
        ]
    }
}

/// Why an entry in the range was left out of the export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// ttsync writes a row only when the project has a client.
    NoProject,
    /// The timer is still running, so there is no duration yet.
    Running,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedEntry {
    pub entry: EntryDetails,
    pub reason: SkipReason,
}

/// What an export of a date range contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub first: NaiveDate,
    pub last: NaiveDate,
    /// Newest start first.
    pub rows: Vec<ExportRow>,
    pub skipped: Vec<SkippedEntry>,
}

impl ExportReport {
    /// Tracked time of the exported rows.
    pub fn total_seconds(&self) -> i64 {
        self.rows.iter().map(|row| row.seconds).sum()
    }

    /// Exported (rounded) time of the rows, in half hours.
    pub fn total_half_hours(&self) -> i64 {
        self.rows.iter().map(|row| row.half_hours).sum()
    }
}

/// Monday of the week containing `today`, through `today`.
pub fn default_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    (week_start(today), today)
}

/// The periods offered by the export view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportPreset {
    ThisWeek,
    LastWeek,
    ThisMonth,
    LastMonth,
}

/// The inclusive local dates of a preset. Weeks start on Monday. `ThisWeek`
/// and `ThisMonth` end today; the two past periods are complete.
pub fn preset_range(preset: ExportPreset, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let monday = week_start(today);
    let first_of_month = today.with_day(1).unwrap_or(today);
    match preset {
        ExportPreset::ThisWeek => (monday, today),
        ExportPreset::LastWeek => (
            monday.checked_sub_days(Days::new(7)).unwrap_or(monday),
            monday.checked_sub_days(Days::new(1)).unwrap_or(monday),
        ),
        ExportPreset::ThisMonth => (first_of_month, today),
        ExportPreset::LastMonth => (
            first_of_month
                .checked_sub_months(Months::new(1))
                .unwrap_or(first_of_month),
            first_of_month
                .checked_sub_days(Days::new(1))
                .unwrap_or(first_of_month),
        ),
    }
}

impl Db {
    /// Collects the entries whose local start date is within `first..=last`.
    /// Finished entries with a project become rows; the others are reported
    /// as skipped.
    pub fn build_export<Tz: TimeZone>(
        &self,
        first: NaiveDate,
        last: NaiveDate,
        tz: &Tz,
    ) -> Result<ExportReport> {
        if first > last {
            return Err(Error::validation(
                "The start date must not be after the end date.",
            ));
        }
        let default_activity = self
            .default_activity()?
            .map_or_else(|| FALLBACK_ACTIVITY.to_owned(), |activity| activity.name);

        let mut rows = Vec::new();
        let mut skipped = Vec::new();
        for details in self.list_entries_for_dates(first, last, tz)? {
            let Some(end) = details.entry.end else {
                skipped.push(SkippedEntry {
                    entry: details,
                    reason: SkipReason::Running,
                });
                continue;
            };
            let Some(project) = &details.project else {
                skipped.push(SkippedEntry {
                    entry: details,
                    reason: SkipReason::NoProject,
                });
                continue;
            };
            let seconds = (end - details.entry.start).num_seconds().max(0);
            rows.push(ExportRow {
                entry_id: details.entry.id,
                date: local_date(details.entry.start, tz),
                seconds,
                half_hours: round_up_half_hours(seconds),
                client: project.client_name.clone(),
                project: project.name.clone(),
                activity: details.activity.as_ref().map_or_else(
                    || default_activity.clone(),
                    |activity| activity.name.clone(),
                ),
                ticket: details.entry.ticket.clone(),
                description: details.entry.description.clone(),
            });
        }
        Ok(ExportReport {
            first,
            last,
            rows,
            skipped,
        })
    }
}

/// Whether Go's `encoding/csv` would put the field inside double quotes.
fn field_needs_quotes(field: &str) -> bool {
    if field.is_empty() {
        return false;
    }
    if field == "\\." {
        return true;
    }
    if field.contains([',', '"', '\r', '\n']) {
        return true;
    }
    field.chars().next().is_some_and(char::is_whitespace)
}

fn push_field(line: &mut String, field: &str) {
    if field_needs_quotes(field) {
        line.push('"');
        line.push_str(&field.replace('"', "\"\""));
        line.push('"');
    } else {
        line.push_str(field);
    }
}

fn push_record<S: AsRef<str>>(text: &mut String, fields: &[S]) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            text.push(',');
        }
        push_field(text, field.as_ref());
    }
    text.push('\n');
}

/// The complete file as text: header plus one line per row.
pub fn csv_text(rows: &[ExportRow]) -> String {
    let mut text = String::new();
    push_record(&mut text, &CSV_HEADER);
    for row in rows {
        push_record(&mut text, &row.fields());
    }
    text
}

/// Header plus one line per row.
pub fn write_csv<W: Write>(rows: &[ExportRow], mut out: W) -> std::io::Result<()> {
    out.write_all(csv_text(rows).as_bytes())?;
    out.flush()
}

/// Writes to `<path>.tmp` in the same directory, then renames over `path`.
/// An existing file is replaced (ttsync also overwrites).
pub fn write_csv_file(rows: &[ExportRow], path: &Path) -> Result<()> {
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp_path = PathBuf::from(tmp_name);

    let written = std::fs::File::create(&tmp_path)
        .and_then(|file| write_csv(rows, file))
        .and_then(|()| std::fs::rename(&tmp_path, path));
    if let Err(error) = written {
        // Best effort: do not leave a half-written file behind.
        let _ = std::fs::remove_file(&tmp_path);
        return Err(Error::Io(error));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn row(description: &str) -> ExportRow {
        ExportRow {
            entry_id: 1,
            date: date("2026-12-08"),
            seconds: 4800,
            half_hours: 3,
            client: "Acme AB".to_owned(),
            project: "Webshop".to_owned(),
            activity: "Programmering".to_owned(),
            ticket: String::new(),
            description: description.to_owned(),
        }
    }

    fn quoted(field: &str) -> String {
        let mut text = String::new();
        push_field(&mut text, field);
        text
    }

    #[test]
    fn rounding_table() {
        let table = [
            (0, 0, "0"),
            (1, 1, "0.5"),
            (1799, 1, "0.5"),
            (1800, 1, "0.5"),
            (1801, 2, "1"),
            (3600, 2, "1"),
            (3601, 3, "1.5"),
            (5400, 3, "1.5"),
            (27_000, 15, "7.5"),
            (28_800, 16, "8"),
            (36_000, 20, "10"),
        ];
        for (seconds, half_hours, text) in table {
            assert_eq!(round_up_half_hours(seconds), half_hours, "{seconds} s");
            assert_eq!(format_half_hours(half_hours), text, "{seconds} s");
        }
    }

    #[test]
    fn quoting_mirrors_go() {
        assert!(!field_needs_quotes(""));
        assert_eq!(quoted(""), "");
        assert_eq!(quoted("a,b"), "\"a,b\"");
        assert_eq!(quoted("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(quoted(" x"), "\" x\"");
        assert_eq!(quoted("\tx"), "\"\tx\"");
        assert_eq!(quoted("\u{a0}x"), "\"\u{a0}x\"");
        assert_eq!(quoted("x "), "x ");
        assert_eq!(quoted("\\."), "\"\\.\"");
        assert_eq!(quoted("\\.x"), "\\.x");
        assert_eq!(quoted("Ärende"), "Ärende");
        assert_eq!(quoted("a;b"), "a;b");
        assert_eq!(quoted("it's"), "it's");
        assert_eq!(quoted("line one\nline two"), "\"line one\nline two\"");
        assert_eq!(quoted("a\rb"), "\"a\rb\"");
    }

    #[test]
    fn header_is_exact() {
        assert_eq!(
            csv_text(&[]),
            "Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning\n"
        );
        assert!(!csv_text(&[]).starts_with('\u{feff}'));
    }

    #[test]
    fn a_row_has_eight_fields_in_column_order() {
        let row = ExportRow {
            ticket: "PROJ-123".to_owned(),
            ..row("Did some work")
        };
        assert_eq!(
            row.fields(),
            [
                "2026-12-08",
                "Normal",
                "1.5",
                "Acme AB",
                "Webshop",
                "Programmering",
                "PROJ-123",
                "Did some work"
            ]
        );

        let mut bytes = Vec::new();
        write_csv(&[row, self::row("")], &mut bytes).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning\n\
             2026-12-08,Normal,1.5,Acme AB,Webshop,Programmering,PROJ-123,Did some work\n\
             2026-12-08,Normal,1.5,Acme AB,Webshop,Programmering,,\n"
        );
    }

    #[test]
    fn default_range_is_monday_through_today() {
        assert_eq!(
            default_range(date("2026-12-09")),
            (date("2026-12-07"), date("2026-12-09"))
        );
        assert_eq!(
            default_range(date("2026-12-07")),
            (date("2026-12-07"), date("2026-12-07"))
        );
        assert_eq!(
            default_range(date("2026-12-13")),
            (date("2026-12-07"), date("2026-12-13"))
        );
    }

    #[test]
    fn preset_ranges() {
        use ExportPreset::{LastMonth, LastWeek, ThisMonth, ThisWeek};
        let range = |preset, today: &str| {
            let (from, to) = preset_range(preset, date(today));
            (from.to_string(), to.to_string())
        };
        let dates = |from: &str, to: &str| (from.to_owned(), to.to_owned());

        // A Wednesday.
        assert_eq!(
            range(ThisWeek, "2026-12-09"),
            dates("2026-12-07", "2026-12-09")
        );
        assert_eq!(
            range(LastWeek, "2026-12-09"),
            dates("2026-11-30", "2026-12-06")
        );
        assert_eq!(
            range(ThisMonth, "2026-12-09"),
            dates("2026-12-01", "2026-12-09")
        );
        assert_eq!(
            range(LastMonth, "2026-12-09"),
            dates("2026-11-01", "2026-11-30")
        );

        // A Monday and a Sunday.
        assert_eq!(
            range(ThisWeek, "2026-12-07"),
            dates("2026-12-07", "2026-12-07")
        );
        assert_eq!(
            range(LastWeek, "2026-12-07"),
            dates("2026-11-30", "2026-12-06")
        );
        assert_eq!(
            range(ThisWeek, "2026-12-13"),
            dates("2026-12-07", "2026-12-13")
        );
        assert_eq!(
            range(LastWeek, "2026-12-13"),
            dates("2026-11-30", "2026-12-06")
        );

        // The first of a month.
        assert_eq!(
            range(ThisMonth, "2026-12-01"),
            dates("2026-12-01", "2026-12-01")
        );
        assert_eq!(
            range(LastMonth, "2026-12-01"),
            dates("2026-11-01", "2026-11-30")
        );

        // January: last month is December of the year before, and last week
        // may cross the year boundary.
        assert_eq!(
            range(LastMonth, "2027-01-15"),
            dates("2026-12-01", "2026-12-31")
        );
        assert_eq!(
            range(LastWeek, "2027-01-06"),
            dates("2026-12-28", "2027-01-03")
        );
        assert_eq!(
            range(ThisWeek, "2027-01-01"),
            dates("2026-12-28", "2027-01-01")
        );

        // Months of different lengths, and a leap year.
        assert_eq!(
            range(LastMonth, "2027-03-31"),
            dates("2027-02-01", "2027-02-28")
        );
        assert_eq!(
            range(LastMonth, "2028-03-15"),
            dates("2028-02-01", "2028-02-29")
        );

        // This week is the default range of the export.
        for today in ["2026-12-07", "2026-12-09", "2026-12-13", "2027-01-01"] {
            assert_eq!(
                preset_range(ThisWeek, date(today)),
                default_range(date(today))
            );
        }
    }

    #[test]
    fn presets_serialise_in_camel_case() {
        for (preset, text) in [
            (ExportPreset::ThisWeek, "thisWeek"),
            (ExportPreset::LastWeek, "lastWeek"),
            (ExportPreset::ThisMonth, "thisMonth"),
            (ExportPreset::LastMonth, "lastMonth"),
        ] {
            assert_eq!(serde_json::to_value(preset).unwrap(), text);
        }
    }

    #[test]
    fn a_report_serialises_with_camel_case_keys() {
        let report = ExportReport {
            first: date("2026-12-07"),
            last: date("2026-12-08"),
            rows: vec![row("Did some work")],
            skipped: Vec::new(),
        };
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "first": "2026-12-07",
                "last": "2026-12-08",
                "rows": [{
                    "entryId": 1,
                    "date": "2026-12-08",
                    "seconds": 4800,
                    "halfHours": 3,
                    "client": "Acme AB",
                    "project": "Webshop",
                    "activity": "Programmering",
                    "ticket": "",
                    "description": "Did some work",
                }],
                "skipped": [],
            })
        );
        assert_eq!(
            serde_json::from_value::<ExportReport>(json).unwrap(),
            report
        );
        assert_eq!(
            serde_json::to_value(SkipReason::NoProject).unwrap(),
            "noProject"
        );
        assert_eq!(
            serde_json::to_value(SkipReason::Running).unwrap(),
            "running"
        );
    }
}
