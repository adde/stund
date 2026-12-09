//! Commands behind the Export view. The format, the rounding and the rule
//! for what is skipped are in `stund_core::export`; every exported string
//! comes from there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, TimeZone};
use stund_core::export::{
    CSV_HEADER, DEFAULT_FILE_NAME, format_half_hours, preset_range, write_csv_file,
};
use stund_core::settings::LAST_EXPORT_DIR;
use stund_core::{Db, ExportPreset, ExportReport};

use crate::dto::{
    DateRange, EntryRow, ExportPresets, ExportPreview, ExportResult, PreviewRow, SkippedRow,
};
use crate::error::CommandError;

pub fn export_presets_impl(today: NaiveDate) -> ExportPresets {
    let range = |preset| {
        let (from, to) = preset_range(preset, today);
        DateRange { from, to }
    };
    ExportPresets {
        this_week: range(ExportPreset::ThisWeek),
        last_week: range(ExportPreset::LastWeek),
        this_month: range(ExportPreset::ThisMonth),
        last_month: range(ExportPreset::LastMonth),
    }
}

fn total_hours_text(report: &ExportReport) -> String {
    format_half_hours(report.total_half_hours())
}

pub fn export_preview_impl<Tz: TimeZone>(
    db: &Db,
    from: NaiveDate,
    to: NaiveDate,
    tz: &Tz,
) -> Result<ExportPreview, CommandError> {
    let report = db.build_export(from, to, tz)?;
    Ok(ExportPreview {
        from: report.first,
        to: report.last,
        header: CSV_HEADER.map(str::to_owned),
        total_hours_text: total_hours_text(&report),
        total_seconds: report.total_seconds(),
        rows: report
            .rows
            .iter()
            .map(|row| PreviewRow {
                entry_id: row.entry_id,
                fields: row.fields(),
                seconds: row.seconds,
            })
            .collect(),
        skipped: report
            .skipped
            .iter()
            .map(|skipped| SkippedRow {
                entry: EntryRow::from_details(&skipped.entry, tz),
                reason: skipped.reason,
            })
            .collect(),
    })
}

/// The folder the save dialog opens in: the first of the candidates that
/// exists — where the last export went, the Downloads folder, the home folder.
pub fn default_export_dir(
    last_export: Option<&Path>,
    downloads: Option<&Path>,
    home: Option<&Path>,
) -> Option<PathBuf> {
    [last_export, downloads, home]
        .into_iter()
        .flatten()
        .find(|dir| dir.is_dir())
        .map(Path::to_path_buf)
}

/// The full path suggested in the save dialog.
pub fn export_default_path_impl(
    db: &Db,
    downloads: Option<&Path>,
    home: Option<&Path>,
) -> Result<String, CommandError> {
    let last = db.get_setting(LAST_EXPORT_DIR)?.map(PathBuf::from);
    let path = match default_export_dir(last.as_deref(), downloads, home) {
        Some(dir) => dir.join(DEFAULT_FILE_NAME),
        None => PathBuf::from(DEFAULT_FILE_NAME),
    };
    Ok(path.to_string_lossy().into_owned())
}

/// `path` with `.csv` appended when it has no extension.
fn with_csv_extension(path: &Path) -> PathBuf {
    if path
        .extension()
        .is_some_and(|extension| !extension.is_empty())
    {
        return path.to_path_buf();
    }
    let mut name = OsString::from(path.as_os_str());
    name.push(if path.as_os_str().to_string_lossy().ends_with('.') {
        "csv"
    } else {
        ".csv"
    });
    PathBuf::from(name)
}

/// Writes the CSV for the period to `path`. The report is built again from
/// the database, so the file reflects the data at the moment of the export.
/// An existing file is replaced; the save dialog has already asked.
pub fn export_csv_impl<Tz: TimeZone>(
    db: &Db,
    from: NaiveDate,
    to: NaiveDate,
    path: &str,
    tz: &Tz,
) -> Result<ExportResult, CommandError> {
    let path = with_csv_extension(Path::new(path.trim()));
    // A bare file name is written to the current folder.
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    if folder.is_some_and(|folder| !folder.is_dir()) {
        return Err(CommandError::validation("That folder does not exist."));
    }

    let report = db.build_export(from, to, tz)?;
    write_csv_file(&report.rows, &path).map_err(|error| match error {
        // The user can act on this by choosing another place.
        stund_core::Error::Io(reason) => {
            CommandError::validation(format!("Could not write the file: {reason}"))
        }
        other => CommandError::from(other),
    })?;

    if let Some(folder) = folder {
        db.set_setting(LAST_EXPORT_DIR, &folder.to_string_lossy())?;
    }
    Ok(ExportResult {
        path: path.to_string_lossy().into_owned(),
        row_count: report.rows.len(),
        total_hours_text: total_hours_text(&report),
    })
}

#[cfg(feature = "gui")]
pub mod cmd {
    use chrono::{Local, NaiveDate, Utc};
    use stund_core::timeutil::local_date;
    use tauri::{AppHandle, Manager, State};

    use crate::dto::{ExportPresets, ExportPreview, ExportResult};
    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn export_presets() -> ExportPresets {
        super::export_presets_impl(local_date(Utc::now(), &Local))
    }

    #[tauri::command]
    pub fn export_preview(
        state: State<AppState>,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<ExportPreview, CommandError> {
        super::export_preview_impl(&*state.db()?, from, to, &Local)
    }

    #[tauri::command]
    pub fn export_default_path(
        app: AppHandle,
        state: State<AppState>,
    ) -> Result<String, CommandError> {
        let downloads = app.path().download_dir().ok();
        let home = app.path().home_dir().ok();
        super::export_default_path_impl(&*state.db()?, downloads.as_deref(), home.as_deref())
    }

    #[tauri::command]
    pub fn export_csv(
        state: State<AppState>,
        from: NaiveDate,
        to: NaiveDate,
        path: String,
    ) -> Result<ExportResult, CommandError> {
        super::export_csv_impl(&*state.db()?, from, to, &path, &Local)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, FixedOffset, NaiveDateTime, Utc};
    use stund_core::{EntryMeta, SkipReason};

    use super::*;
    use crate::error::ErrorKind;

    /// The expected export of the fixture below, shared with the core's tests.
    const GOLDEN: &[u8] =
        include_bytes!("../../../../crates/stund-core/tests/fixtures/export_golden.csv");

    fn tz() -> FixedOffset {
        FixedOffset::east_opt(3600).unwrap()
    }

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

    /// The golden fixture of the export specification.
    fn golden_fixture() -> Db {
        let mut db = Db::open_in_memory().unwrap();
        let acme = db.create_client("Acme AB").unwrap().id;
        let webshop = db.create_project(acme, "Webshop", None).unwrap().id;
        let nordic = db.create_client("Nordic \"Fika\" Co").unwrap().id;
        let intranet = db.create_project(nordic, "Intranät", None).unwrap().id;
        let activities = db.list_activities(false).unwrap();
        let id_of = |name: &str| activities.iter().find(|a| a.name == name).unwrap().id;
        let (programming, meeting) = (id_of("Programmering"), id_of("Möte"));

        let meta =
            |project: Option<i64>, activity: Option<i64>, ticket: &str, text: &str| EntryMeta {
                project_id: project,
                activity_id: activity,
                ticket: ticket.to_owned(),
                description: text.to_owned(),
            };
        let entries = [
            (
                meta(
                    Some(webshop),
                    Some(programming),
                    "PROJ-123",
                    "Did some work",
                ),
                "2026-12-08 09:00",
                "2026-12-08 10:20",
            ),
            (
                meta(Some(webshop), Some(meeting), "", "Standup, planning"),
                "2026-12-08 13:00",
                "2026-12-08 13:30",
            ),
            (
                meta(Some(intranet), None, "", "Said \"hej\""),
                "2026-12-07 08:00",
                "2026-12-07 12:00",
            ),
            (
                meta(Some(webshop), Some(programming), "OPS-9", ""),
                "2026-12-07 23:30",
                "2026-12-08 00:30",
            ),
            (
                meta(None, Some(programming), "", "Unsorted"),
                "2026-12-08 15:00",
                "2026-12-08 15:45",
            ),
            (
                meta(Some(webshop), Some(programming), "", "Outside range"),
                "2026-12-06 10:00",
                "2026-12-06 11:00",
            ),
        ];
        for (meta, start, end) in entries {
            db.create_entry(&meta, local(start), local(end)).unwrap();
        }
        db.start_timer(
            &meta(Some(webshop), Some(programming), "", "In progress"),
            local("2026-12-08 16:00"),
        )
        .unwrap();
        db
    }

    #[test]
    fn presets_are_computed_for_today() {
        let presets = export_presets_impl(date("2026-12-09"));
        assert_eq!(
            presets.this_week,
            DateRange {
                from: date("2026-12-07"),
                to: date("2026-12-09")
            }
        );
        assert_eq!(presets.last_week.from, date("2026-11-30"));
        assert_eq!(presets.this_month.from, date("2026-12-01"));
        assert_eq!(presets.last_month.to, date("2026-11-30"));
    }

    #[test]
    fn the_preview_shows_exactly_what_the_file_will_contain() {
        let db = golden_fixture();
        let preview =
            export_preview_impl(&db, date("2026-12-07"), date("2026-12-08"), &tz()).unwrap();

        assert_eq!(
            (preview.from, preview.to),
            (date("2026-12-07"), date("2026-12-08"))
        );
        let golden = std::str::from_utf8(GOLDEN).unwrap();
        let mut lines = golden.lines();
        assert_eq!(preview.header.join(","), lines.next().unwrap());

        assert_eq!(preview.rows.len(), 4);
        for (row, line) in preview.rows.iter().zip(lines) {
            // Lines without quoted fields can be compared field by field.
            if !line.contains('"') {
                let expected: Vec<&str> = line.split(',').collect();
                assert_eq!(row.fields.to_vec(), expected);
            }
        }
        // The quoted ones are shown unquoted in the preview.
        assert_eq!(preview.rows[0].fields[7], "Standup, planning");
        assert_eq!(preview.rows[3].fields[3], "Nordic \"Fika\" Co");
        assert_eq!(preview.rows[3].fields[7], "Said \"hej\"");

        let seconds: Vec<i64> = preview.rows.iter().map(|row| row.seconds).collect();
        assert_eq!(seconds, [1800, 4800, 3600, 14_400]);
        assert_eq!(preview.total_hours_text, "7");
        assert_eq!(preview.total_seconds, 24_600);

        let skipped: Vec<(&str, SkipReason)> = preview
            .skipped
            .iter()
            .map(|s| (s.entry.description.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                ("In progress", SkipReason::Running),
                ("Unsorted", SkipReason::NoProject)
            ]
        );
        assert_eq!(preview.skipped[1].entry.start_time, "15:00");
        assert_eq!(preview.skipped[0].entry.end_time, None);
    }

    #[test]
    fn a_backwards_period_is_a_validation_error() {
        let db = golden_fixture();
        let error =
            export_preview_impl(&db, date("2026-12-09"), date("2026-12-08"), &tz()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Validation);
        assert_eq!(
            error.message,
            "The start date must not be after the end date."
        );
    }

    #[test]
    fn exporting_writes_the_golden_file_and_remembers_the_folder() {
        let db = golden_fixture();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("week.csv");

        let result = export_csv_impl(
            &db,
            date("2026-12-07"),
            date("2026-12-08"),
            path.to_str().unwrap(),
            &tz(),
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), GOLDEN);
        assert_eq!(result.path, path.to_string_lossy());
        assert_eq!(result.row_count, 4);
        assert_eq!(result.total_hours_text, "7");
        assert_eq!(
            db.get_setting(LAST_EXPORT_DIR).unwrap().as_deref(),
            Some(dir.path().to_str().unwrap())
        );

        // The folder used last is where the next dialog opens.
        let suggestion = export_default_path_impl(&db, None, None).unwrap();
        assert_eq!(
            suggestion,
            dir.path().join("time-entries.csv").to_string_lossy()
        );
    }

    #[test]
    fn a_missing_extension_is_appended() {
        let db = golden_fixture();
        let dir = tempfile::tempdir().unwrap();
        let export = |name: &str| {
            export_csv_impl(
                &db,
                date("2026-12-07"),
                date("2026-12-08"),
                dir.path().join(name).to_str().unwrap(),
                &tz(),
            )
            .unwrap()
            .path
        };
        let file = |name: &str| dir.path().join(name).to_string_lossy().into_owned();

        assert_eq!(export("week"), file("week.csv"));
        assert_eq!(export("week."), file("week.csv"));
        assert_eq!(export("week.txt"), file("week.txt"));
        assert_eq!(export("week.CSV"), file("week.CSV"));
        assert!(dir.path().join("week.csv").exists());
    }

    #[test]
    fn a_folder_that_does_not_exist_is_refused_and_nothing_is_written() {
        let db = golden_fixture();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("week.csv");
        let error = export_csv_impl(
            &db,
            date("2026-12-07"),
            date("2026-12-08"),
            path.to_str().unwrap(),
            &tz(),
        )
        .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Validation);
        assert_eq!(error.message, "That folder does not exist.");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        assert_eq!(db.get_setting(LAST_EXPORT_DIR).unwrap(), None);
    }

    #[test]
    fn a_file_that_cannot_be_written_is_a_validation_error() {
        let db = golden_fixture();
        let dir = tempfile::tempdir().unwrap();
        // The target is an existing folder, so it cannot be replaced by a file.
        let target = dir.path().join("taken.csv");
        std::fs::create_dir(&target).unwrap();
        let error = export_csv_impl(
            &db,
            date("2026-12-07"),
            date("2026-12-08"),
            target.to_str().unwrap(),
            &tz(),
        )
        .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Validation);
        assert!(
            error.message.starts_with("Could not write the file: "),
            "{}",
            error.message
        );
    }

    #[test]
    fn an_empty_period_writes_only_the_header() {
        let db = golden_fixture();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.csv");
        let result = export_csv_impl(
            &db,
            date("2026-11-01"),
            date("2026-11-02"),
            path.to_str().unwrap(),
            &tz(),
        )
        .unwrap();
        assert_eq!(
            (result.row_count, result.total_hours_text.as_str()),
            (0, "0")
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning\n"
        );
    }

    #[test]
    fn the_default_folder_is_the_first_candidate_that_exists() {
        let last = tempfile::tempdir().unwrap();
        let downloads = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let gone = last.path().join("gone");
        let (last, downloads, home) = (last.path(), downloads.path(), home.path());

        let pick =
            |a: Option<&Path>, b: Option<&Path>, c: Option<&Path>| default_export_dir(a, b, c);
        assert_eq!(
            pick(Some(last), Some(downloads), Some(home)).as_deref(),
            Some(last)
        );
        assert_eq!(
            pick(Some(&gone), Some(downloads), Some(home)).as_deref(),
            Some(downloads)
        );
        assert_eq!(
            pick(None, Some(downloads), Some(home)).as_deref(),
            Some(downloads)
        );
        assert_eq!(
            pick(Some(&gone), Some(&gone), Some(home)).as_deref(),
            Some(home)
        );
        assert_eq!(pick(None, None, Some(home)).as_deref(), Some(home));
        assert_eq!(pick(Some(&gone), None, None), None);
        assert_eq!(pick(None, None, None), None);

        // Without any folder the suggestion is just the file name.
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            export_default_path_impl(&db, None, None).unwrap(),
            "time-entries.csv"
        );
        assert_eq!(
            export_default_path_impl(&db, Some(downloads), Some(home)).unwrap(),
            downloads.join("time-entries.csv").to_string_lossy()
        );
    }

    fn keys(value: &serde_json::Value) -> Vec<&str> {
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn json_shapes() {
        let db = golden_fixture();
        let preview =
            export_preview_impl(&db, date("2026-12-07"), date("2026-12-08"), &tz()).unwrap();
        let json = serde_json::to_value(&preview).unwrap();
        assert_eq!(
            keys(&json),
            [
                "from",
                "header",
                "rows",
                "skipped",
                "to",
                "totalHoursText",
                "totalSeconds"
            ]
        );
        assert_eq!(json["from"], "2026-12-07");
        assert_eq!(json["header"].as_array().unwrap().len(), 8);
        assert_eq!(json["header"][6], "Ärendenummer");
        assert_eq!(keys(&json["rows"][0]), ["entryId", "fields", "seconds"]);
        assert_eq!(json["rows"][0]["fields"].as_array().unwrap().len(), 8);
        assert_eq!(keys(&json["skipped"][0]), ["entry", "reason"]);
        assert_eq!(json["skipped"][0]["reason"], "running");
        assert_eq!(json["skipped"][1]["reason"], "noProject");
        assert_eq!(json["skipped"][1]["entry"]["startTime"], "15:00");

        let result = ExportResult {
            path: "/tmp/x.csv".to_owned(),
            row_count: 4,
            total_hours_text: "7".to_owned(),
        };
        assert_eq!(
            keys(&serde_json::to_value(result).unwrap()),
            ["path", "rowCount", "totalHoursText"]
        );

        let presets = serde_json::to_value(export_presets_impl(date("2026-12-09"))).unwrap();
        assert_eq!(
            keys(&presets),
            ["lastMonth", "lastWeek", "thisMonth", "thisWeek"]
        );
        assert_eq!(
            presets["thisWeek"],
            serde_json::json!({ "from": "2026-12-07", "to": "2026-12-09" })
        );
    }
}
