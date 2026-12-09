//! The add/edit entry form: defaults, the linked start / end / duration
//! fields, validation, and turning the texts into the instants to store.
//!
//! The GUI holds the text the user typed and shows what these functions
//! return, so times and durations are parsed in exactly one place.

use chrono::{
    DateTime, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Timelike, Utc,
};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::{ActivityRef, EntryDetails, EntryMeta, ProjectRef, TimeEntry};
use crate::timeutil::{
    add_seconds, format_hm, local_date, local_to_utc, parse_duration, parse_time_of_day,
};

/// A duration above this gets a "is it right?" hint. It does not block saving.
const LONG_SECONDS: i64 = 16 * 3600;

/// Which of the three time fields the user just committed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeField {
    Start,
    End,
    Duration,
}

/// Which of end and duration the user set; the other one follows from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LastEdited {
    End,
    Duration,
}

/// The state of the form. The three `*_text` fields hold what is in the
/// inputs, whether it can be read as a time or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryForm {
    /// `None` for a new entry.
    pub id: Option<i64>,
    pub running: bool,
    pub meta: EntryMeta,
    /// For labelling a selected project that is archived.
    pub project: Option<ProjectRef>,
    /// For labelling a selected activity that is archived.
    pub activity: Option<ActivityRef>,
    /// Local date of the start.
    pub date: NaiveDate,
    pub start_text: String,
    /// Empty while running.
    pub end_text: String,
    /// Empty while running.
    pub duration_text: String,
    pub last_edited: LastEdited,
    /// The instants as stored, for an entry being edited. Used to keep their
    /// seconds when the user did not change a time.
    #[serde(with = "chrono::serde::ts_seconds_option")]
    pub original_start: Option<DateTime<Utc>>,
    #[serde(with = "chrono::serde::ts_seconds_option")]
    pub original_end: Option<DateTime<Utc>>,
}

/// A form after [`recalc`], with what to show around it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormCheck {
    /// The form with readable texts rewritten in canonical form.
    pub form: EntryForm,
    pub start_error: Option<String>,
    pub end_error: Option<String>,
    pub duration_error: Option<String>,
    pub ends_next_day: bool,
    /// The duration is above 16 hours.
    pub long_warning: bool,
    pub can_save: bool,
}

fn clock_text(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

fn local_naive<Tz: TimeZone>(t: DateTime<Utc>, tz: &Tz) -> NaiveDateTime {
    t.with_timezone(tz).naive_local()
}

fn to_minute(t: NaiveDateTime) -> NaiveDateTime {
    t.with_second(0)
        .and_then(|t| t.with_nanosecond(0))
        .unwrap_or(t)
}

fn message(error: Error) -> String {
    error.to_string()
}

/// Defaults for a new entry: the last hour, ending at `now_local` rounded
/// down to five minutes.
pub fn new_form(
    default_activity_id: Option<i64>,
    last_project: Option<ProjectRef>,
    now_local: NaiveDateTime,
) -> EntryForm {
    let now = to_minute(now_local);
    let end = now - TimeDelta::minutes(i64::from(now.minute() % 5));
    let start = end - TimeDelta::hours(1);
    EntryForm {
        id: None,
        running: false,
        meta: EntryMeta {
            project_id: last_project.as_ref().map(|project| project.id),
            activity_id: default_activity_id,
            ticket: String::new(),
            description: String::new(),
        },
        project: last_project,
        activity: None,
        // The date is that of the start: just after midnight the last hour
        // began yesterday.
        date: start.date(),
        start_text: clock_text(start.time()),
        end_text: clock_text(end.time()),
        duration_text: format_hm(3600),
        last_edited: LastEdited::End,
        original_start: None,
        original_end: None,
    }
}

/// The form for editing an existing entry.
pub fn form_from_entry<Tz: TimeZone>(entry: &EntryDetails, tz: &Tz) -> EntryForm {
    let start = local_naive(entry.entry.start, tz);
    let end = entry.entry.end.map(|end| local_naive(end, tz));
    EntryForm {
        id: Some(entry.entry.id),
        running: entry.entry.is_running(),
        meta: entry.entry.meta(),
        project: entry.project.clone(),
        activity: entry.activity.clone(),
        date: start.date(),
        start_text: clock_text(start.time()),
        end_text: end.map(|end| clock_text(end.time())).unwrap_or_default(),
        // The form works in minutes, so the duration shown is the one
        // between the two times shown.
        duration_text: end
            .map(|end| format_hm((to_minute(end) - to_minute(start)).num_seconds()))
            .unwrap_or_default(),
        last_edited: LastEdited::End,
        original_start: Some(entry.entry.start),
        original_end: entry.entry.end,
    }
}

/// The end as an instant and a time of day, `seconds` after `start`.
fn end_after<Tz: TimeZone>(
    start: DateTime<Utc>,
    seconds: i64,
    tz: &Tz,
) -> Result<(DateTime<Utc>, NaiveTime)> {
    let end = add_seconds(start, seconds)?;
    Ok((end, local_naive(end, tz).time()))
}

/// The end as an instant, given its time of day: on the date of the start, or
/// on the next day when it is not later than the start.
fn end_at<Tz: TimeZone>(
    date: NaiveDate,
    start: NaiveTime,
    end: NaiveTime,
    tz: &Tz,
) -> Result<DateTime<Utc>> {
    if end == start {
        return Err(Error::validation("Start and end are the same."));
    }
    let end_date = if end > start {
        date
    } else {
        date.checked_add_days(Days::new(1))
            .ok_or_else(|| Error::validation("The date is out of range."))?
    };
    local_to_utc(end_date, end, tz)
}

/// The stored instants of an entry that begins and ends within one minute,
/// while the form still shows that minute for both. Start and end then look
/// the same, which is refused for anything typed; without this exception such
/// an entry could not be opened and saved, not even to give it a project.
fn untouched_short<Tz: TimeZone>(
    form: &EntryForm,
    start_time: NaiveTime,
    end_time: NaiveTime,
    tz: &Tz,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let (start, end) = (form.original_start?, form.original_end?);
    let shown = form.date.and_time(start_time);
    let untouched = start_time == end_time
        && end > start
        && to_minute(local_naive(start, tz)) == shown
        && to_minute(local_naive(end, tz)) == shown;
    untouched.then_some((start, end))
}

/// A duration typed by the user, in whole minutes.
fn duration_minutes(text: &str) -> Result<i64> {
    let seconds = parse_duration(text)?;
    let whole = seconds - seconds % 60;
    if whole == 0 {
        return Err(Error::validation("Duration must be at least one minute."));
    }
    Ok(whole)
}

/// Re-derives the linked fields after the user committed `edited`. A changed
/// date counts as `TimeField::Start`.
///
/// - Committing the end recomputes the duration; an end that is not later
///   than the start means the next day.
/// - Committing the duration recomputes the end.
/// - Committing the start keeps whichever of the two was edited last and
///   recomputes the other.
///
/// A field that can be read is rewritten in canonical form (`930` → `09:30`,
/// `1,5` → `1:30`). One that cannot keeps its text and gets the message.
pub fn recalc<Tz: TimeZone>(mut form: EntryForm, edited: TimeField, tz: &Tz) -> FormCheck {
    let mut start_error = None;
    let mut end_error = None;
    let mut duration_error = None;
    let mut ends_next_day = false;
    let mut long_warning = false;

    // The start: its time of day, and the instant when that time exists.
    let start = match parse_time_of_day(&form.start_text) {
        Ok(time) => {
            form.start_text = clock_text(time);
            match local_to_utc(form.date, time, tz) {
                Ok(instant) => Some((time, instant)),
                Err(error) => {
                    start_error = Some(message(error));
                    None
                }
            }
        }
        Err(error) => {
            start_error = Some(message(error));
            None
        }
    };

    if form.running {
        // A running entry has neither end nor duration; only the start counts.
        form.end_text.clear();
        form.duration_text.clear();
    } else {
        let source = match edited {
            TimeField::End => LastEdited::End,
            TimeField::Duration => LastEdited::Duration,
            TimeField::Start => form.last_edited,
        };
        form.last_edited = source;

        let mut span = None;
        match source {
            LastEdited::End => match parse_time_of_day(&form.end_text) {
                Ok(end_time) => {
                    form.end_text = clock_text(end_time);
                    if let Some((start_time, start_instant)) = start {
                        if let Some(stored) = untouched_short(&form, start_time, end_time, tz) {
                            span = Some(stored);
                        } else {
                            match end_at(form.date, start_time, end_time, tz) {
                                Ok(end) => span = Some((start_instant, end)),
                                Err(error) => end_error = Some(message(error)),
                            }
                        }
                    }
                }
                Err(error) => end_error = Some(message(error)),
            },
            LastEdited::Duration => match duration_minutes(&form.duration_text) {
                Ok(seconds) => {
                    form.duration_text = format_hm(seconds);
                    if let Some((_, start_instant)) = start {
                        match end_after(start_instant, seconds, tz) {
                            Ok((end, end_time)) => {
                                form.end_text = clock_text(end_time);
                                span = Some((start_instant, end));
                            }
                            Err(error) => duration_error = Some(message(error)),
                        }
                    }
                }
                Err(error) => duration_error = Some(message(error)),
            },
        }

        if let Some((start_instant, end)) = span {
            let seconds = (end - start_instant).num_seconds();
            if seconds <= 0 {
                end_error = Some("End must be after start.".to_owned());
            } else {
                if source == LastEdited::End {
                    form.duration_text = format_hm(seconds);
                }
                ends_next_day = local_date(end, tz) > form.date;
                long_warning = seconds > LONG_SECONDS;
            }
        }
    }

    let can_save = start_error.is_none() && end_error.is_none() && duration_error.is_none();
    FormCheck {
        form,
        start_error,
        end_error,
        duration_error,
        ends_next_day,
        long_warning,
        can_save,
    }
}

/// `computed` — an instant built from the form's texts, so on a whole
/// minute — or the stored instant if that shows as the same local date and
/// minute. This keeps the seconds of a time the user did not change.
fn keep_seconds<Tz: TimeZone>(
    original: Option<DateTime<Utc>>,
    computed: DateTime<Utc>,
    tz: &Tz,
) -> DateTime<Utc> {
    match original {
        Some(original)
            if to_minute(local_naive(original, tz)) == to_minute(local_naive(computed, tz)) =>
        {
            original
        }
        _ => computed,
    }
}

/// The instants to store: the start, and the end unless the entry is running.
/// Errors are `Validation` with the message to show.
///
/// Entries made by the timer have seconds in their instants, while the form
/// shows minutes. A time the user left as it was keeps its stored instant, so
/// opening an entry and saving it without touching the times changes nothing.
pub fn resolve<Tz: TimeZone>(
    form: &EntryForm,
    tz: &Tz,
) -> Result<(DateTime<Utc>, Option<DateTime<Utc>>)> {
    let start_time = parse_time_of_day(&form.start_text)?;
    let start_minute = local_to_utc(form.date, start_time, tz)?;
    let start = keep_seconds(form.original_start, start_minute, tz);
    if form.running {
        return Ok((start, None));
    }

    let end_minute = match form.last_edited {
        LastEdited::End => {
            let end_time = parse_time_of_day(&form.end_text)?;
            if let Some((start, end)) = untouched_short(form, start_time, end_time, tz) {
                return Ok((start, Some(end)));
            }
            end_at(form.date, start_time, end_time, tz)?
        }
        LastEdited::Duration => {
            let seconds = duration_minutes(&form.duration_text)?;
            end_after(start_minute, seconds, tz)?.0
        }
    };
    let end = keep_seconds(form.original_end, end_minute, tz);
    if end <= start {
        return Err(Error::validation("End must be after start."));
    }
    Ok((start, Some(end)))
}

impl Db {
    /// Creates or updates an entry from the form, depending on `form.id`.
    pub fn save_form<Tz: TimeZone>(
        &mut self,
        form: &EntryForm,
        tz: &Tz,
        now: DateTime<Utc>,
    ) -> Result<TimeEntry> {
        let (start, end) = resolve(form, tz)?;
        match form.id {
            Some(id) => self.update_entry(id, &form.meta, start, end, now),
            None => {
                let end = end.ok_or_else(|| Error::validation("A new entry needs an end time."))?;
                self.create_entry(&form.meta, start, end)
            }
        }
    }
}
