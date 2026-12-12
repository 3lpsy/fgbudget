use std::future::Future;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use fgbudget_webui_hook_resource::PAGE_STEP;
use fgbudget_webui_model::{
    Backend, Date, Listing, LogEntry, LogFilter, LogLevel, Page, PageRequest, read_listing,
};
use fgbudget_webui_model_fixture::FixtureBackend;
use serde_json::json;

use crate::offset::offset_at;
use crate::range::{QuickPick, field_bound, from_field, range_words, to_field};
use crate::words::{LEVEL_CHOICES, day_before, field_pairs, level_word, time_of_day};

/// The fixture never waits, so one poll finishes any of its calls.
fn now<T>(call: impl Future<Output = T>) -> T {
    let mut call = std::pin::pin!(call);
    match call.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the fixture waited"),
    }
}

/// How many records the page reads first, and adds at each step.
const STEP: usize = PAGE_STEP as usize;

/// The log from its top, `wanted` records deep, as the page reads it.
fn read(backend: &Rc<dyn Backend>, filter: &LogFilter, wanted: usize) -> Listing<LogEntry> {
    let wanted = u32::try_from(wanted).unwrap();
    now(read_listing(wanted, |page| {
        backend.logs_page(filter.clone(), page)
    }))
    .unwrap()
}

/// The step behind `after`.
fn read_on(backend: &Rc<dyn Backend>, filter: &LogFilter, after: String) -> Page<LogEntry> {
    let page = PageRequest {
        size: Some(PAGE_STEP),
        after: Some(after),
    };
    now(backend.logs_page(filter.clone(), page)).unwrap()
}

/// 2026-11-16 12:34:56 UTC, in milliseconds.
const NOON: i64 = 1_794_832_496_789;
/// 2026-11-01 06:00 UTC, when a zone like US Eastern goes from four hours behind UTC to five.
const FALL_BACK: i64 = 1_793_512_800_000;
const HOUR_MS: i64 = 3_600_000;

/// A zone that is always `hours` ahead of UTC.
fn fixed(hours: i64) -> impl Fn(i64) -> i64 {
    move |_| hours * 3_600
}

/// Four hours behind UTC until `FALL_BACK`, five after.
fn falling_back(at_ms: i64) -> i64 {
    if at_ms < FALL_BACK {
        -4 * 3_600
    } else {
        -5 * 3_600
    }
}

#[test]
fn log_time_is_the_viewers_time_of_day_to_the_second() {
    assert_eq!(time_of_day(0, 0), "00:00:00");
    assert_eq!(time_of_day(NOON, 0), "12:34:56");
    assert_eq!(time_of_day(NOON, -6 * 3_600), "06:34:56");
    assert_eq!(time_of_day(NOON, 13 * 3_600), "01:34:56");
    assert_eq!(time_of_day(-1, 0), "23:59:59");
    assert_eq!(offset_at(NOON), 0);
}

#[test]
fn log_day_is_named_only_when_it_is_not_today() {
    let today = Date::new(2026, 11, 16).unwrap();
    assert_eq!(day_before(NOON, 0, today), None);
    assert_eq!(
        day_before(NOON - 86_400_000, 0, today),
        Some("Nov 15".to_owned())
    );
    assert_eq!(
        day_before(NOON, 13 * 3_600, today),
        Some("Nov 17".to_owned())
    );
}

#[test]
fn log_fields_are_pairs_without_quotes_around_text() {
    let fields = json!({ "method": "GET", "slow": true, "status": 200 });
    let entry = LogEntry {
        seq: 1,
        at_ms: 0,
        level: LogLevel::Info,
        target: "fgbudget_router".into(),
        message: "request".into(),
        request_id: None,
        fields: fields.as_object().cloned().unwrap(),
    };
    let pairs = field_pairs(&entry);
    assert_eq!(pairs.len(), 3);
    assert!(pairs.contains(&("method".to_owned(), "GET".to_owned())));
    assert!(pairs.contains(&("slow".to_owned(), "true".to_owned())));
    assert!(pairs.contains(&("status".to_owned(), "200".to_owned())));
}

#[test]
fn log_levels_read_as_plain_words() {
    let labels: Vec<&str> = LEVEL_CHOICES.iter().map(|(_, label)| *label).collect();
    assert_eq!(
        labels,
        [
            "Everything",
            "Without debug detail",
            "Warnings and errors",
            "Errors only"
        ]
    );
    for (value, _) in LEVEL_CHOICES.iter().skip(1) {
        assert!(LogLevel::parse(value).is_some(), "{value} is not a level");
    }
    assert_eq!(LogLevel::parse(LEVEL_CHOICES[0].0), None);
    assert_eq!(level_word(LogLevel::Warn), "Warning");
    assert_eq!(level_word(LogLevel::Error), "Error");
    assert_eq!(level_word(LogLevel::Trace), "Trace");
}

#[test]
fn log_range_picks_start_at_the_viewers_hour_midnight_and_week() {
    let now = NOON / 1_000;
    assert_eq!(
        QuickPick::LastHour.since_ms(now, fixed(0)),
        (now - 3_600) * 1_000
    );
    assert_eq!(
        QuickPick::LastWeek.since_ms(now, fixed(0)),
        (now - 604_800) * 1_000
    );
    let midnight = Date::new(2026, 11, 16).unwrap().unix();
    assert_eq!(QuickPick::Today.since_ms(now, fixed(0)), midnight * 1_000);
    // Thirteen hours ahead it is already the 17th there.
    let ahead = 13 * 3_600;
    assert_eq!(
        QuickPick::Today.since_ms(now, fixed(13)),
        (midnight + 86_400 - ahead) * 1_000
    );
    let labels = QuickPick::ALL.map(QuickPick::label);
    assert_eq!(labels, ["Last hour", "Today", "Last 7 days"]);
}

#[test]
fn log_range_fields_hold_the_viewers_minute_and_read_back_to_it() {
    let minute = NOON - NOON.rem_euclid(60_000);
    assert_eq!(to_field(NOON, fixed(0)), "2026-11-16T12:34");
    assert_eq!(to_field(NOON, fixed(-6)), "2026-11-16T06:34");
    assert_eq!(from_field("2026-11-16T12:34", fixed(0)), Some(minute));
    assert_eq!(from_field("2026-11-16T06:34:20", fixed(-6)), Some(minute));
    for bad in [
        "",
        "2026-11-16",
        "2026-11-16T25:00",
        "2026-11-16T12:61",
        "soon",
    ] {
        assert_eq!(from_field(bad, fixed(0)), None, "{bad}");
    }
}

#[test]
fn log_range_chip_names_its_ends_and_a_day_that_is_not_today() {
    let today = Date::new(2026, 11, 16).unwrap();
    let (earlier, yesterday) = (NOON - 3_600_000, NOON - 86_400_000);
    assert_eq!(range_words(None, None, fixed(0), today), "");
    assert_eq!(
        range_words(Some(earlier), None, fixed(0), today),
        "Since 11:34"
    );
    assert_eq!(
        range_words(None, Some(NOON), fixed(0), today),
        "Until 12:34"
    );
    assert_eq!(
        range_words(Some(yesterday), Some(NOON), fixed(0), today),
        "Nov 15 12:34 to 12:34"
    );
}

#[test]
fn log_range_reads_each_moment_at_its_own_offset_across_a_daylight_saving_change() {
    // Three days before the change it was four hours behind, not the five of now.
    let before = FALL_BACK - 72 * HOUR_MS;
    assert_eq!(to_field(before, falling_back), "2026-10-29T02:00");
    assert_eq!(from_field("2026-10-29T02:00", falling_back), Some(before));
    // Past the change the first guess, four behind, would be an hour early.
    let after = FALL_BACK + 2 * HOUR_MS;
    assert_eq!(from_field("2026-11-01T03:00", falling_back), Some(after));
    // Today, on the day of the change, began while it was still four behind.
    let today = Date::new(2026, 11, 1).unwrap();
    let midday = (FALL_BACK + 11 * HOUR_MS) / 1_000;
    let midnight = QuickPick::Today.since_ms(midday, falling_back);
    assert_eq!(midnight, FALL_BACK - 2 * HOUR_MS);
    assert_eq!(
        range_words(Some(before), Some(after), falling_back, today),
        "Oct 29 02:00 to 03:00"
    );
}

#[test]
fn log_range_keeps_both_occurrences_of_a_repeated_hour_and_exact_bounds() {
    let first = FALL_BACK - HOUR_MS / 2 + 12_345;
    let second = first + HOUR_MS;
    for original in [first, second] {
        let typed = to_field(original, falling_back);
        assert_eq!(typed, "2026-11-01T01:30");
        for is_end in [false, true] {
            assert_eq!(
                field_bound(&typed, Some(original), is_end, falling_back),
                Some(original)
            );
            assert_eq!(field_bound("", Some(original), is_end, falling_back), None);
        }
    }
    // A newly entered repeated time chooses the earlier occurrence, regardless of the old bound.
    let earlier = FALL_BACK - HOUR_MS / 2;
    for original in [None, Some(FALL_BACK + 2 * HOUR_MS)] {
        assert_eq!(
            field_bound("2026-11-01T01:30", original, false, falling_back),
            Some(earlier)
        );
        assert_eq!(
            field_bound("2026-11-01T01:30", original, true, falling_back),
            Some(earlier + 59_999)
        );
    }
    let last_hour = QuickPick::LastHour.since_ms((second + HOUR_MS) / 1_000, falling_back);
    assert_eq!(
        field_bound(
            &to_field(last_hour, falling_back),
            Some(last_hour),
            false,
            falling_back
        ),
        Some(last_hour)
    );
}

#[test]
fn log_range_moves_a_skipped_wall_time_forward_by_the_gap() {
    let change = (Date::new(2026, 3, 8).unwrap().unix() + 7 * 3_600) * 1_000;
    let spring = |at_ms| {
        if at_ms < change {
            -5 * 3_600
        } else {
            -4 * 3_600
        }
    };
    assert_eq!(
        from_field("2026-03-08T02:30", spring),
        Some(change + HOUR_MS / 2)
    );
}

#[test]
fn log_reads_a_page_at_a_time_and_a_refresh_reads_as_deep_as_the_list() {
    let backend: Rc<dyn Backend> = Rc::new(FixtureBackend::default());
    let all = LogFilter::default();
    let first = read(&backend, &all, STEP);
    assert_eq!(first.items.len(), STEP);
    let after = first.next.clone().unwrap();
    let second = read_on(&backend, &all, after);
    assert_eq!(second.items.len(), STEP);
    assert!(first.items[STEP - 1].seq > second.items[0].seq);
    let deep = read(&backend, &all, 2 * STEP);
    assert_eq!(deep.items[STEP..], second.items[..]);
    assert_eq!(deep.next, second.next);
    // The whole log has no cursor behind it, however much was wanted.
    let whole = read(&backend, &all, 10_000);
    assert_eq!((whole.items.len(), whole.next), (128, None));
    let oldest = LogFilter {
        oldest_first: true,
        ..LogFilter::default()
    };
    let turned = read(&backend, &oldest, STEP);
    assert!(turned.items[0].seq < turned.items[1].seq);
}
