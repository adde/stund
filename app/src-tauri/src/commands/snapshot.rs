//! The snapshot: one read that feeds the timer card, the entry list, the
//! pickers and the sidebar.

use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use stund_core::timeutil::{local_date, start_of_day_utc, week_start};
use stund_core::{Db, EntryDetails, group_by_day, total_seconds};

use crate::dto::{Day, EntryRow, Snapshot};
use crate::error::CommandError;

/// How many days of history the entry list shows before "Load older entries".
pub const DEFAULT_HISTORY_DAYS: u64 = 14;

pub fn get_snapshot_impl<Tz: TimeZone>(
    db: &Db,
    history_from: Option<NaiveDate>,
    now: DateTime<Utc>,
    tz: &Tz,
) -> Result<Snapshot, CommandError> {
    let today = local_date(now, tz);
    let week_start = week_start(today);
    let history_from = history_from.unwrap_or_else(|| {
        today
            .checked_sub_days(Days::new(DEFAULT_HISTORY_DAYS))
            .unwrap_or(today)
    });

    // One query covers both the visible history and the week total.
    let query_from = start_of_day_utc(history_from.min(week_start), tz);
    let finished: Vec<EntryDetails> = db
        .list_entries(query_from, DateTime::<Utc>::MAX_UTC)?
        .into_iter()
        .filter(|details| !details.entry.is_running())
        .collect();
    let week_finished_seconds = total_seconds(&finished, week_start, today, tz, now);

    let mut days: Vec<Day> = group_by_day(&finished, tz, now)
        .into_iter()
        .filter(|group| group.date >= history_from)
        .map(|group| Day {
            date: group.date,
            finished_seconds: group.total_seconds,
            entries: group
                .entries
                .into_iter()
                .map(|details| EntryRow::from_details(details, tz))
                .collect(),
        })
        .collect();

    // The running entry is not listed in any day, but its day exists so the
    // frontend has somewhere to show the running total.
    let running = db
        .running_entry()?
        .map(|details| EntryRow::from_details(&details, tz));
    if let Some(running) = &running
        && running.date >= history_from
        && !days.iter().any(|day| day.date == running.date)
    {
        days.push(Day {
            date: running.date,
            finished_seconds: 0,
            entries: Vec::new(),
        });
        days.sort_by_key(|day| std::cmp::Reverse(day.date));
    }

    Ok(Snapshot {
        today,
        week_start,
        history_from,
        tree: db.project_tree(false)?,
        activities: db.list_activities(false)?,
        default_activity_id: db.default_activity()?.map(|activity| activity.id),
        running,
        days,
        week_finished_seconds,
        has_older: db.has_entries_before(start_of_day_utc(history_from, tz))?,
    })
}

#[cfg(feature = "gui")]
pub mod cmd {
    use chrono::{Local, NaiveDate, Utc};
    use tauri::State;

    use crate::dto::Snapshot;
    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn get_snapshot(
        state: State<AppState>,
        history_from: Option<NaiveDate>,
    ) -> Result<Snapshot, CommandError> {
        let db = state.db()?;
        super::get_snapshot_impl(&db, history_from, Utc::now(), &Local)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, NaiveDateTime};
    use stund_core::EntryMeta;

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
    }

    fn fixture() -> Fixture {
        let db = Db::open_in_memory().unwrap();
        let acme = db.create_client("Acme AB").unwrap();
        let webshop = db.create_project(acme.id, "Webshop", None).unwrap().id;
        let programming = db.default_activity().unwrap().unwrap().id;
        Fixture {
            db,
            webshop,
            programming,
        }
    }

    impl Fixture {
        fn add(&self, description: &str, start: &str, end: &str) -> i64 {
            let meta = EntryMeta {
                project_id: Some(self.webshop),
                activity_id: Some(self.programming),
                ticket: String::new(),
                description: description.to_owned(),
            };
            self.db
                .create_entry(&meta, local(start), local(end))
                .unwrap()
                .id
        }

        fn snapshot(&self, history_from: Option<&str>, now: &str) -> Snapshot {
            get_snapshot_impl(&self.db, history_from.map(date), local(now), &tz()).unwrap()
        }
    }

    /// Wednesday 2026-12-09 at 12:00 local time.
    const NOW: &str = "2026-12-09 12:00";

    #[test]
    fn an_empty_database_gives_an_empty_snapshot() {
        let f = fixture();
        let snapshot = f.snapshot(None, NOW);
        assert_eq!(snapshot.today, date("2026-12-09"));
        assert_eq!(snapshot.week_start, date("2026-12-07"));
        assert_eq!(snapshot.history_from, date("2026-11-25"));
        assert!(snapshot.days.is_empty());
        assert_eq!(snapshot.running, None);
        assert_eq!(snapshot.week_finished_seconds, 0);
        assert!(!snapshot.has_older);
        assert_eq!(snapshot.tree.len(), 1);
        assert_eq!(snapshot.activities.len(), 2);
        assert_eq!(snapshot.default_activity_id, Some(f.programming));
    }

    #[test]
    fn entries_are_grouped_by_local_day_newest_first() {
        let f = fixture();
        f.add("monday", "2026-12-07 08:00", "2026-12-07 12:00");
        let morning = f.add("tuesday morning", "2026-12-08 09:00", "2026-12-08 10:20");
        let afternoon = f.add("tuesday afternoon", "2026-12-08 13:00", "2026-12-08 15:00");
        f.add("last week", "2026-12-04 10:00", "2026-12-04 11:00");

        let snapshot = f.snapshot(None, NOW);
        let dates: Vec<NaiveDate> = snapshot.days.iter().map(|day| day.date).collect();
        assert_eq!(
            dates,
            [date("2026-12-08"), date("2026-12-07"), date("2026-12-04")]
        );

        let tuesday = &snapshot.days[0];
        assert_eq!(tuesday.finished_seconds, 4800 + 7200);
        let ids: Vec<i64> = tuesday.entries.iter().map(|row| row.id).collect();
        assert_eq!(ids, [afternoon, morning]);

        let row = &tuesday.entries[1];
        assert_eq!(row.description, "tuesday morning");
        assert_eq!(row.date, date("2026-12-08"));
        assert_eq!(row.start_time, "09:00");
        assert_eq!(row.end_time.as_deref(), Some("10:20"));
        assert_eq!(row.end_day_offset, 0);
        assert_eq!(row.seconds, Some(4800));
        assert_eq!(row.start, local("2026-12-08 09:00").timestamp());
        assert_eq!(row.end, Some(local("2026-12-08 10:20").timestamp()));
        assert_eq!(row.project.as_ref().unwrap().client_name, "Acme AB");
        assert_eq!(row.activity.as_ref().unwrap().name, "Programmering");

        // The week total covers Monday through today, not last week.
        assert_eq!(snapshot.week_finished_seconds, 14_400 + 4800 + 7200);
    }

    #[test]
    fn an_entry_crossing_midnight_belongs_to_its_start_date() {
        let f = fixture();
        f.add("late", "2026-12-07 23:30", "2026-12-08 00:30");
        let snapshot = f.snapshot(None, NOW);
        assert_eq!(snapshot.days.len(), 1);
        assert_eq!(snapshot.days[0].date, date("2026-12-07"));

        let row = &snapshot.days[0].entries[0];
        assert_eq!(row.start_time, "23:30");
        assert_eq!(row.end_time.as_deref(), Some("00:30"));
        assert_eq!(row.end_day_offset, 1);
        assert_eq!(row.seconds, Some(3600));
    }

    #[test]
    fn the_running_entry_is_separate_but_its_day_exists() {
        let mut f = fixture();
        f.add("done", "2026-12-08 09:00", "2026-12-08 10:00");
        let running =
            f.db.start_timer(&EntryMeta::default(), local("2026-12-09 11:00"))
                .unwrap();

        let snapshot = f.snapshot(None, NOW);
        let row = snapshot.running.as_ref().unwrap();
        assert_eq!(row.id, running.id);
        assert_eq!(row.date, date("2026-12-09"));
        assert_eq!(row.start_time, "11:00");
        assert_eq!(
            (row.end, row.end_time.as_deref(), row.seconds),
            (None, None, None)
        );
        assert_eq!(row.end_day_offset, 0);

        // Today exists as a day without rows; the running entry is in no day.
        assert_eq!(snapshot.days.len(), 2);
        assert_eq!(snapshot.days[0].date, date("2026-12-09"));
        assert_eq!(snapshot.days[0].finished_seconds, 0);
        assert!(snapshot.days[0].entries.is_empty());
        assert!(
            snapshot
                .days
                .iter()
                .flat_map(|day| &day.entries)
                .all(|row| row.id != running.id)
        );
        // Running time is not part of the finished totals.
        assert_eq!(snapshot.week_finished_seconds, 3600);
    }

    #[test]
    fn a_running_entry_shares_its_day_with_finished_entries() {
        let mut f = fixture();
        f.add("done", "2026-12-09 09:00", "2026-12-09 10:00");
        f.db.start_timer(&EntryMeta::default(), local("2026-12-09 11:00"))
            .unwrap();
        let snapshot = f.snapshot(None, NOW);
        assert_eq!(snapshot.days.len(), 1);
        assert_eq!(snapshot.days[0].entries.len(), 1);
        assert_eq!(snapshot.days[0].finished_seconds, 3600);
    }

    #[test]
    fn a_running_entry_older_than_the_history_adds_no_day() {
        let mut f = fixture();
        f.db.start_timer(&EntryMeta::default(), local("2026-11-01 11:00"))
            .unwrap();
        let snapshot = f.snapshot(None, NOW);
        assert!(snapshot.running.is_some());
        assert!(snapshot.days.is_empty());
    }

    #[test]
    fn history_defaults_to_fourteen_days_and_excludes_older_entries() {
        let f = fixture();
        f.add("on the first day", "2026-11-25 09:00", "2026-11-25 10:00");
        f.add("the day before", "2026-11-24 09:00", "2026-11-24 10:00");

        let snapshot = f.snapshot(None, NOW);
        assert_eq!(snapshot.history_from, date("2026-11-25"));
        let dates: Vec<NaiveDate> = snapshot.days.iter().map(|day| day.date).collect();
        assert_eq!(dates, [date("2026-11-25")]);

        assert!(snapshot.has_older);

        let older = f.snapshot(Some("2026-11-01"), NOW);
        assert_eq!(older.history_from, date("2026-11-01"));
        assert_eq!(older.days.len(), 2);
        assert!(!older.has_older);
    }

    #[test]
    fn the_week_total_does_not_depend_on_the_history() {
        let f = fixture();
        f.add("monday", "2026-12-07 08:00", "2026-12-07 12:00");
        f.add("tuesday", "2026-12-08 09:00", "2026-12-08 10:00");

        // A history that starts after Monday still counts Monday in the week.
        let snapshot = f.snapshot(Some("2026-12-08"), NOW);
        assert_eq!(snapshot.days.len(), 1);
        assert_eq!(snapshot.week_finished_seconds, 14_400 + 3600);
    }

    #[test]
    fn archived_items_are_left_out_of_the_pickers_but_stay_on_entries() {
        let f = fixture();
        f.add("old", "2026-12-08 09:00", "2026-12-08 10:00");
        f.db.set_project_archived(f.webshop, true).unwrap();
        f.db.set_activity_archived(f.programming, true).unwrap();

        let snapshot = f.snapshot(None, NOW);
        assert!(snapshot.tree.is_empty());
        assert_eq!(snapshot.activities.len(), 1);
        // The default is reported even when archived; the frontend only
        // preselects activities it can offer.
        assert_eq!(snapshot.default_activity_id, Some(f.programming));
        let row = &snapshot.days[0].entries[0];
        assert_eq!(row.project.as_ref().unwrap().name, "Webshop");
        assert_eq!(row.activity.as_ref().unwrap().name, "Programmering");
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
    fn json_shape_of_snapshot_day_and_entry_row() {
        let mut f = fixture();
        f.add("done", "2026-12-08 09:00", "2026-12-08 10:00");
        f.db.start_timer(&EntryMeta::default(), local("2026-12-09 11:00"))
            .unwrap();
        let json = serde_json::to_value(f.snapshot(None, NOW)).unwrap();

        assert_eq!(
            keys(&json),
            [
                "activities",
                "days",
                "defaultActivityId",
                "hasOlder",
                "historyFrom",
                "running",
                "today",
                "tree",
                "weekFinishedSeconds",
                "weekStart",
            ]
        );
        assert_eq!(json["today"], "2026-12-09");
        assert_eq!(json["weekStart"], "2026-12-07");

        let day = &json["days"][1];
        assert_eq!(keys(day), ["date", "entries", "finishedSeconds"]);
        assert_eq!(day["date"], "2026-12-08");

        let row = &day["entries"][0];
        assert_eq!(
            keys(row),
            [
                "activity",
                "date",
                "description",
                "end",
                "endDayOffset",
                "endTime",
                "id",
                "project",
                "seconds",
                "start",
                "startTime",
                "ticket",
            ]
        );
        assert!(row["start"].is_number());
        assert_eq!(row["startTime"], "09:00");
        assert_eq!(
            keys(&row["project"]),
            ["clientId", "clientName", "color", "id", "name"]
        );
        assert_eq!(keys(&row["activity"]), ["id", "name"]);

        let running = &json["running"];
        assert!(running["end"].is_null());
        assert!(running["endTime"].is_null());
        assert!(running["seconds"].is_null());
        assert!(running["project"].is_null());

        assert_eq!(keys(&json["tree"][0]), ["client", "projects"]);
        assert_eq!(
            keys(&json["tree"][0]["projects"][0]),
            ["archived", "clientId", "color", "id", "name"]
        );
        assert_eq!(keys(&json["activities"][0]), ["archived", "id", "name"]);
    }
}
