//! Time: civil-date math, absolute/relative date parsing, query time windows,
//! history intent. All instants are unix seconds UTC; relative phrases resolve
//! in the clock's fixed local offset.

use std::time::{SystemTime, UNIX_EPOCH};

const DAY: i64 = 86_400;
/// Open-ended bounds for "since"/"before" windows: wide enough to swallow any
/// real timestamp, narrow enough to leave room for arithmetic.
const FAR: i64 = i64::MAX / 2;
const NEAR: i64 = i64::MIN / 2;

/// "Now" plus the local UTC offset used to interpret calendar phrases.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: i64,
    pub tz_offset_secs: i32,
}

impl Clock {
    /// System time; offset from NEOCORTEX_TZ ("+05:30", "-08:00", "Z"), default the system local offset.
    pub fn system() -> Clock {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Clock {
            now,
            tz_offset_secs: tz_offset(std::env::var("NEOCORTEX_TZ").ok().as_deref()),
        }
    }
}

/// Half-open [start, end) interval of unix seconds plus the matched text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub end: i64,
    pub matched: String,
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    // Howard Hinnant, days_from_civil.
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = i64::from(m) + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of days_from_civil.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

/// True when one token is a whole ISO date or year-month ("2025-05-01", "2025-05").
pub fn is_iso_date_token(s: &str) -> bool {
    parse_iso_date(s).is_some() || parse_year_month(s).is_some()
}

/// One instant from a whole input string: unix seconds, ISO date/datetime
/// (local offset unless Z/offset given), or a relative phrase ("today",
/// "yesterday", "3 days ago", "last month" -> start of that period).
pub fn parse_instant(s: &str, clock: &Clock) -> Option<i64> {
    let expr = normalize(s);
    if expr.is_empty() {
        return None;
    }
    let digits = expr.bytes().all(|b| b.is_ascii_digit());
    // A 4-digit whole input is a year ("2024" -> that year's window); any
    // other all-digit input is a unix second, including pre-2001 ones.
    if digits && expr.len() != 4 {
        return expr.parse::<i64>().ok();
    }
    let toks: Vec<&str> = expr.split_whitespace().collect();
    if let Some(t) = iso_instant(&toks, clock.tz_offset_secs) {
        return Some(t);
    }
    // "N weeks/months ago" is that exact day; a window start would lose it.
    if let [k, what, "ago"] = toks.as_slice() {
        let off = clock.tz_offset_secs;
        let today = local_days(clock.now, off);
        let (y, m, d) = civil_from_days(today);
        match (num(k), unit(what)) {
            (Some(k), Some(Unit::Week)) => return Some(day_start(today - 7 * k, off)),
            (Some(k), Some(Unit::Month)) => {
                let (py, pm) = add_months(y, m, -k);
                let d = d.min(days_in_month(py, pm));
                return Some(day_start(days_from_civil(py, pm, d), off));
            }
            _ => {}
        }
    }
    let window = parse_window(s, clock).map(|w| w.start);
    if window.is_some() {
        return window;
    }
    // A 4-digit year the calendar parser rejected is still a real unix second
    // (the first hours of 1970).
    if digits {
        return expr.parse::<i64>().ok();
    }
    None
}

/// A whole input string as an interval ("2026-03", "March 2025", "last week",
/// "yesterday", "2024", "since 2026-01-01", "between X and Y").
pub fn parse_window(s: &str, clock: &Clock) -> Option<Window> {
    let raw = s.trim();
    if raw.is_empty() {
        return None;
    }
    let (start, end) = resolve_range(&normalize(raw), clock)?;
    Some(Window {
        start,
        end,
        matched: raw.to_string(),
    })
}

/// A "from X to Y" or "between X and Y" span as (start, exclusive end).
pub fn parse_span(s: &str, clock: &Clock) -> Option<(i64, i64)> {
    let expr = normalize(s);
    if !(expr.starts_with("from ") || expr.starts_with("between ")) {
        return None;
    }
    resolve_range(&expr, clock)
}

/// The dates a memory's text states. `start` is the day (or month/year) the
/// memory became true; `end` is the exclusive end of a written range, which is
/// the day after the written last day ("from July 6 to August 14" ends on the
/// 15th, so "three days, Sep 7 to Sep 9" lasts three days). `start` is None
/// when the text only states an end ("until October 15").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextDates {
    pub start: Option<Window>,
    pub end: Option<i64>,
    pub matched: String,
}

/// Everything a memory's text states about its dates: a written range, an
/// end-only "until", or one precise date. None when the text has no usable
/// date, several unrelated dates, or only a vague phrase: a wrong date is
/// worse than none.
pub fn text_dates(text: &str, clock: &Clock) -> Option<TextDates> {
    let mut text = text.to_string();
    match find_range(&text, clock) {
        RangeScan::Found(start, end) => {
            let rest = text.replacen(&start.matched, " ", 1);
            if find_window(&rest, clock).is_some() {
                return None;
            }
            return Some(TextDates {
                matched: start.matched.clone(),
                start: Some(start),
                end: Some(end),
            });
        }
        // A range-shaped phrase we declined must not date the memory through
        // one of its ends ("Pages 1990 to 2010" is a list, not a period), but
        // it must not erase an independent date in the same sentence either.
        RangeScan::Declined(spans) => text = blank_spans(&text, &spans),
        RangeScan::None => {}
    }
    let text = text.as_str();
    if let Some((end, matched)) = find_until(text, clock) {
        let rest = text.replacen(&matched, " ", 1);
        if find_window(&rest, clock).is_some() {
            return None;
        }
        return Some(TextDates {
            start: None,
            end: Some(end),
            matched,
        });
    }
    let first = find_window(text, clock).filter(|w| datable(&w.matched))?;
    // "The last week of the sprint" is the final week of it, not last week.
    if partitive(text, &first.matched) {
        return None;
    }
    // "twenty-one days ago" is a compound number, not "one day ago".
    if glued_left(text, &first.matched) {
        return None;
    }
    let rest = text.replacen(&first.matched, " ", 1);
    if find_window(&rest, clock).is_some() {
        return None;
    }
    // "N weeks/months ago" is that exact day, not the start of its week or
    // month: the caller asked for a date, not a period.
    let (start, end) =
        ago_window(&normalize(&first.matched), clock).unwrap_or((first.start, first.end));
    Some(TextDates {
        start: Some(Window {
            start,
            end,
            matched: first.matched.clone(),
        }),
        end: None,
        matched: first.matched,
    })
}

/// First temporal expression found inside free text (a recall query).
pub fn find_window(text: &str, clock: &Clock) -> Option<Window> {
    let words = words(text);
    // (byte start, byte end, window); earliest start wins, then longest.
    let mut best: Option<(usize, usize, Window)> = None;
    for (i, &(start, _)) in words.iter().enumerate() {
        if let Some((best_start, _, _)) = &best {
            if start > *best_start {
                break;
            }
        }
        let prev = i.checked_sub(1).map(|p| &text[words[p].0..words[p].1]);
        for &(_, end) in words.iter().take((i + 12).min(words.len())).skip(i) {
            let raw = &text[start..end];
            let Some(window) = parse_window(raw, clock) else {
                continue;
            };
            if !standalone_ok(&normalize(raw), prev) {
                continue;
            }
            let longer = match &best {
                Some((best_start, best_end, _)) => {
                    start < *best_start || (start == *best_start && end > *best_end)
                }
                None => true,
            };
            if longer {
                best = Some((start, end, window));
            }
        }
    }
    best.map(|(_, _, window)| window)
}

/// What scanning free text for a written range found: an accepted range, or a
/// range-shaped phrase we declined (a list, a schedule, a cut date), which
/// must not date the memory through one of its ends either.
enum RangeScan {
    None,
    /// Byte spans of every declined phrase.
    Declined(Vec<(usize, usize)>),
    Found(Window, i64),
}

/// The first written range in free text ("from X to Y", "X to Y", "X - Y",
/// "between X and Y") as a start window and its exclusive end.
fn find_range(text: &str, clock: &Clock) -> RangeScan {
    let words = words(text);
    let mut best: Option<(usize, usize, (i64, i64, i64))> = None;
    let mut declined: Vec<(usize, usize)> = Vec::new();
    for (i, &(start, _)) in words.iter().enumerate() {
        if let Some((best_start, _, _)) = &best {
            if start > *best_start {
                break;
            }
        }
        for &(_, end) in words.iter().take((i + 12).min(words.len())).skip(i) {
            let raw = &text[start..end];
            let Some(parts) = range_expr(raw, clock) else {
                continue;
            };
            if !range_allowed(text, start, end, &parts) {
                declined.push((start, end));
                continue;
            }
            let longer = match &best {
                Some((best_start, best_end, _)) => {
                    start < *best_start || (start == *best_start && end > *best_end)
                }
                None => true,
            };
            if longer {
                best = Some((start, end, (parts.start, parts.start_end, parts.end)));
            }
        }
    }
    match best {
        Some((s, e, (ws, we, span_end))) => RangeScan::Found(
            Window {
                start: ws,
                end: we,
                matched: text[s..e].to_string(),
            },
            span_end,
        ),
        None if !declined.is_empty() => RangeScan::Declined(declined),
        None => RangeScan::None,
    }
}

/// The text with every declined range phrase blanked out, so its ends cannot
/// date the memory through the single-date scan.
fn blank_spans(text: &str, spans: &[(usize, usize)]) -> String {
    let mut spans = spans.to_vec();
    spans.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (s, e) in spans {
        let s = s.max(at);
        if s >= e {
            continue;
        }
        out.push_str(&text[at..s]);
        for c in text[s..e].chars() {
            out.push(if c.is_whitespace() { c } else { ' ' });
        }
        at = e;
    }
    out.push_str(&text[at..]);
    out
}

/// "until Y": an end with no start. The start keeps the caller's rule.
fn find_until(text: &str, clock: &Clock) -> Option<(i64, String)> {
    let words = words(text);
    for (i, &(start, _)) in words.iter().enumerate() {
        // Longest match at the same start: "until 2026-11-15" must not stop at
        // the bare year.
        let mut best: Option<(usize, i64)> = None;
        for &(_, end) in words.iter().take((i + 4).min(words.len())).skip(i) {
            let raw = &text[start..end];
            let expr = normalize(raw);
            let Some(rest) = expr.strip_prefix("until ") else {
                continue;
            };
            let Some((_, e2)) = resolve(rest, clock) else {
                continue;
            };
            if best.is_none_or(|(best_end, _)| end > best_end) {
                best = Some((end, e2));
            }
        }
        if let Some((end, at)) = best {
            return Some((at, text[start..end].to_string()));
        }
    }
    None
}

/// Two resolved ends of a written range, and what kind of pair they form.
struct RangeParts {
    start: i64,
    start_end: i64,
    end: i64,
    /// Both ends are bare four-digit years ("1990 to 2000").
    years: bool,
    /// Both ends name a weekday and nothing else ("Tuesday to Thursday").
    weekdays: bool,
    /// The phrase itself names its period ("from X", "between X and Y").
    prefixed: bool,
    /// Neither end names a year, and the start in the clock's year is still
    /// ahead ("December 24 to January 2" written in October).
    future_start: bool,
}

/// "from A to B" / "between A and B" / "A to B" / "A - B" as a resolved
/// pair with the bounds of its start window.
fn range_expr(raw: &str, clock: &Clock) -> Option<RangeParts> {
    let expr = normalize(raw);
    if let Some(rest) = expr.strip_prefix("from ") {
        let (a, b) = split_pair(rest)?;
        return span_pair(a, b, clock, true);
    }
    if let Some(rest) = expr.strip_prefix("between ") {
        let (a, b) = rest.split_once(" and ")?;
        return span_pair(a.trim(), b.trim(), clock, true);
    }
    let (a, b) = split_pair(&expr)?;
    span_pair(a, b, clock, false)
}

fn split_pair(expr: &str) -> Option<(&str, &str)> {
    for sep in [" to ", " until ", " - ", " through "] {
        if let Some((a, b)) = expr.split_once(sep) {
            return Some((a.trim(), b.trim()));
        }
    }
    None
}

fn span_pair(a: &str, b: &str, clock: &Clock, prefixed: bool) -> Option<RangeParts> {
    let (start, start_end) = resolve(a, clock)?;
    // A written last day resolves to that whole day's window, so its end is
    // already the exclusive bound ("from July 6 to August 14" ends on the 15th).
    let (_, end) = resolve(b, clock)?;
    // A yearless pair is read in the clock's year, not each end's most recent
    // occurrence: "December 24 to January 2" written in October is the
    // upcoming shutdown, not last year's.
    let yearless = !names_year(a) && !names_year(b);
    let future_start = yearless && current_year_start(a, clock).is_some_and(|s| s > clock.now);
    Some(RangeParts {
        start,
        start_end,
        end,
        years: parse_year(a.trim()).is_some() && parse_year(b.trim()).is_some(),
        weekdays: weekday_end(a).is_some() && weekday_end(b).is_some(),
        prefixed,
        future_start,
    })
}

/// True when the expression names its year ("2026-07-06", "July 6 2026").
fn names_year(expr: &str) -> bool {
    expr.split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() == 4)
}

/// The start of a yearless month-day expression in the clock's year, so a
/// range is judged by the dates it names rather than by `most_recent_day`.
fn current_year_start(expr: &str, clock: &Clock) -> Option<i64> {
    let toks: Vec<&str> = expr.split_whitespace().collect();
    let (m, d) = match toks.as_slice() {
        [mo] => (month_index(mo)?, 1),
        [mo, dd] => match month_index(mo) {
            Some(m) => (m, parse_day(dd)?),
            None => (month_index(dd)?, parse_day(mo)?),
        },
        _ => return None,
    };
    let off = clock.tz_offset_secs;
    let (y, _, _) = civil_from_days(local_days(clock.now, off));
    month_day_window(y, m, d, off).map(|w| w.0)
}

/// The weekday an endpoint names, when naming a weekday is all it does
/// ("Monday"; two words ending in a weekday also resolve to that day).
fn weekday_end(expr: &str) -> Option<i64> {
    let toks: Vec<&str> = expr.split_whitespace().collect();
    if toks.len() > 2 {
        return None;
    }
    weekday_index(toks.last()?)
}

/// Whether a resolved pair is a range this parser can stand behind.
fn range_allowed(text: &str, start: usize, end: usize, parts: &RangeParts) -> bool {
    // Both sides must form one forward interval; a range that would end before
    // it starts is not a date this parser can stand behind.
    if parts.end <= parts.start {
        return false;
    }
    // Both endpoints must be whole date tokens: "to 2026-10" is the cut end of
    // "to 2026-10-10", not a month window.
    let date_char = |c: char| matches!(c, '-' | '/' | ':');
    if text[end..].chars().next().is_some_and(date_char)
        || text[..start].chars().next_back().is_some_and(date_char)
    {
        return false;
    }
    // A bare pair of four-digit numbers is a period only when the sentence says
    // so ("in 2019 to 2021"); page numbers, serials and sample ids are not.
    if parts.years && !parts.prefixed && !period_cue_before(text, start) {
        return false;
    }
    // A weekday pair is a weekly pattern, not one finished interval, with or
    // without "from" or "every": "from Monday to Friday" is the same standing
    // schedule as "Monday to Friday every week".
    if parts.weekdays {
        return false;
    }
    // A yearless pair whose start is still ahead is not a finished interval:
    // reading it through `most_recent_day` would record last year's dates.
    if parts.future_start {
        return false;
    }
    true
}

fn period_cue_before(text: &str, start: usize) -> bool {
    normalize(&text[..start])
        .split_whitespace()
        .next_back()
        .is_some_and(|prev| {
            matches!(
                prev,
                "in" | "during"
                    | "since"
                    | "throughout"
                    | "year"
                    | "years"
                    | "decade"
                    | "period"
                    | "century"
            )
        })
}

/// True when the phrase is partitive: "the last week of the sprint" is the
/// final week of the sprint, not the week before this one.
fn partitive(text: &str, matched: &str) -> bool {
    let m = normalize(matched);
    !m.is_empty() && has_phrase(&normalize(text), &format!("the {m} of"))
}

/// True when the matched phase starts inside a hyphenated compound: in
/// "twenty-one days ago" the match "one days ago" is not one day ago.
fn glued_left(text: &str, matched: &str) -> bool {
    text.find(matched).is_some_and(|i| text[..i].ends_with('-'))
}

/// "N days/weeks/months ago" as the exact day, not the start of its week or
/// month.
fn ago_window(expr: &str, clock: &Clock) -> Option<(i64, i64)> {
    let toks: Vec<&str> = expr.split_whitespace().collect();
    let [k, what, "ago"] = toks.as_slice() else {
        return None;
    };
    let (k, unit) = (num(k)?, unit(what)?);
    let off = clock.tz_offset_secs;
    let today = local_days(clock.now, off);
    let days = match unit {
        Unit::Day => today - k,
        Unit::Week => today - 7 * k,
        Unit::Month => {
            let (y, m, d) = civil_from_days(today);
            let (py, pm) = add_months(y, m, -k);
            days_from_civil(py, pm, d.min(days_in_month(py, pm)))
        }
        // A year phrase keeps its window start; it is not a day.
        Unit::Year => return None,
    };
    Some(day_window(days, off))
}

/// A single expression precise enough to date a memory. Vague phrases stay
/// out: a wrong date is worse than none.
fn datable(matched: &str) -> bool {
    let m = normalize(matched);
    if matches!(
        m.as_str(),
        "yesterday" | "last night" | "this morning" | "this afternoon"
    ) {
        return true;
    }
    // "N days/weeks/months ago", N = 1 ("1 day ago", "one week ago") included.
    if let Some(rest) = m.strip_suffix(" ago") {
        if let [_, what] = rest.split_whitespace().collect::<Vec<_>>().as_slice() {
            if unit(what).is_some_and(|u| !matches!(u, Unit::Year)) {
                return true;
            }
        }
    }
    if let Some(rest) = m.strip_prefix("last ") {
        if weekday_index(rest).is_some() || matches!(rest, "week" | "month" | "year") {
            return true;
        }
    }
    let ranged = ["since ", "before ", "after ", "until ", "between ", "from "]
        .iter()
        .any(|p| m.starts_with(p))
        || m.contains(" to ")
        || m.contains(" and ");
    // A run of exactly four digits is a year ("2025", "2027-06-15", "03/04/2025").
    let year = m
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() == 4);
    year && !ranged
}

/// True when the text states a future plan or arrangement: "will", "going
/// to", "plan to", "next <unit|weekday>", "in <N> <unit>". A bare future date
/// is not a cue: a decision about a future date was still made now.
pub fn plan_intent(text: &str, _clock: &Clock) -> bool {
    let lower = text.to_lowercase();
    let toks: Vec<&str> = words(&lower).iter().map(|&(s, e)| &lower[s..e]).collect();
    if toks
        .iter()
        .any(|t| matches!(*t, "will" | "shall" | "gonna" | "won't"))
    {
        return true;
    }
    for phrase in [
        "going to",
        "plan to",
        "plans to",
        "planned to",
        "planning to",
        "intend to",
        "intends to",
        "intended to",
        "scheduled to",
    ] {
        if has_phrase(&lower, phrase) {
            return true;
        }
    }
    for i in 0..toks.len() {
        if toks[i] == "next"
            && i + 1 < toks.len()
            && (unit(toks[i + 1]).is_some() || weekday_index(toks[i + 1]).is_some())
        {
            return true;
        }
        if toks[i] == "in"
            && i + 2 < toks.len()
            && num(toks[i + 1]).is_some()
            && unit(toks[i + 2]).is_some()
        {
            return true;
        }
    }
    false
}

/// True when the text states a repeating rule ("every Monday", "weekly",
/// "each month", "on Mondays"). The rule text itself is kept in the content.
pub fn recurrence(text: &str) -> bool {
    let lower = text.to_lowercase();
    let toks: Vec<&str> = words(&lower).iter().map(|&(s, e)| &lower[s..e]).collect();
    for t in &toks {
        if matches!(
            *t,
            "weekly" | "daily" | "monthly" | "annually" | "annual" | "biweekly" | "fortnightly"
        ) {
            return true;
        }
        if weekday_plural(t) {
            return true;
        }
    }
    for i in 0..toks.len() {
        if !matches!(toks[i], "every" | "each") {
            continue;
        }
        for &w in toks.iter().skip(i + 1).take(3) {
            if weekday_index(w).is_some() || weekday_plural(w) || unit(w).is_some() {
                return true;
            }
            // "every six months", "every other week": keep looking past a
            // number or "other", but stop at the first unrelated word.
            if w == "other" || num(w).is_some() || matches!(w, "a" | "an" | "one") {
                continue;
            }
            break;
        }
    }
    false
}

/// The first date in the text that lies after `clock.now` (the start of a
/// plan), if one resolves.
pub fn future_window(text: &str, clock: &Clock) -> Option<Window> {
    find_window(text, clock).filter(|w| w.start > clock.now)
}

/// True when the question is about intentions or the future ("plans",
/// "upcoming", "schedule"): planned memories may be shown for these.
pub fn wants_plans(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "plan",
        "plans",
        "planned",
        "planning",
        "upcoming",
        "future",
        "schedule",
        "scheduled",
        "roadmap",
        "goal",
        "goals",
    ]
    .iter()
    .any(|word| has_phrase(&lower, word))
}

/// True when the question asks about a future event's date or state ("when
/// does the deploy freeze start", "is the v1 API deprecated"). Recall then
/// keeps planned rows whose content matches the question, instead of dropping
/// every plan as not-yet-current.
pub fn future_event_intent(text: &str) -> bool {
    let lower = text.to_lowercase();
    let trimmed = lower.trim_start();
    if [
        "when ",
        "when's ",
        "what date",
        "what day",
        "what time",
        "which date",
    ]
    .iter()
    .any(|start| trimmed.starts_with(start))
        || lower.contains("how soon")
    {
        return true;
    }
    const CUES: &[&str] = &[
        "deprecat",
        "shutdown",
        "shut down",
        "freeze",
        "launch",
        "go live",
        "release date",
        "deadline",
        "kickoff",
        "kick-off",
        "scheduled",
        "schedule",
        "upcoming",
        "postpone",
        "cancel",
        "start date",
        "end date",
    ];
    CUES.iter().any(|cue| lower.contains(cue))
}

/// True when the question asks about order in time ("first", "before",
/// "after", "earlier", "later", "which came first").
pub fn ordering_intent(text: &str) -> bool {
    let lower = text.to_lowercase();
    for phrase in [
        "which came first",
        "which happened first",
        "what happened first",
        "in order",
        "order of",
        "chronological",
        "timeline",
        "sequence",
        "most recent",
        "oldest memory",
        "oldest event",
        "oldest fact",
        "oldest record",
        "newest memory",
        "newest event",
        "newest fact",
        "newest record",
        "at first",
        "in the beginning",
    ] {
        if has_phrase(&lower, phrase) {
            return true;
        }
    }
    let toks: Vec<&str> = words(&lower).iter().map(|&(s, e)| &lower[s..e]).collect();
    for (i, tok) in toks.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| toks[j]);
        let next = toks.get(i + 1).copied();
        match *tok {
            // "look after the dog", "named after her aunt", "the day after":
            // the word carries no sequence meaning.
            "after" => {
                let phrasal = matches!(
                    prev,
                    Some(
                        "look"
                            | "looks"
                            | "looked"
                            | "looking"
                            | "name"
                            | "named"
                            | "ask"
                            | "asks"
                            | "asked"
                            | "go"
                            | "goes"
                            | "going"
                            | "went"
                            | "day"
                            | "days"
                            | "soon"
                            | "right"
                            | "ever"
                            | "short"
                            | "long"
                    )
                );
                if !phrasal && next != Some("all") {
                    return true;
                }
            }
            // H3-13b: "who led X before Mira" names a successor, not a
            // sequence question. A time value after "before" ("who did I
            // meet before 2024", "before March") still orders by date.
            "before" => {
                if before_is_sequence(&toks, i) {
                    return true;
                }
            }
            "earlier" | "later" | "initially" | "originally" => return true,
            // "the first thing I do", "first place": an idiom, not a sequence.
            "first" if !matches!(next, Some("thing" | "things" | "place")) => return true,
            _ => {}
        }
    }
    false
}

/// The past predicates a predecessor frame can carry ("who led X before Y").
/// The same list `past_state_intent` recognises, so the frame and the boost
/// agree on what a past-tense question is.
fn is_past_predicate(tok: &str) -> bool {
    matches!(
        tok,
        "led"
            | "lead"
            | "used"
            | "use"
            | "owned"
            | "own"
            | "managed"
            | "manage"
            | "worked"
            | "work"
            | "lived"
            | "live"
            | "reviewed"
            | "review"
    )
}

/// True when the question's subject is unknown and the holder is asked —
/// "who led X before Y" — rather than named with the object asked ("who did
/// Tessa lead before Y", "which project did Tessa lead before Y"). Only the
/// first shape is a predecessor frame: in the second the answer is a list of
/// objects, so the chronological order is the answer.
fn subject_unknown(toks: &[&str], i: usize) -> bool {
    toks[..i]
        .windows(2)
        .any(|w| w[0] == "who" && is_past_predicate(w[1]))
}

/// The "before"-arm classification shared by [`ordering_intent`] and
/// [`predecessor_frame`]: true when the frame names a date (a sequence
/// question), false when it names a successor ("who led ... before <non-time
/// word>").
fn before_is_sequence(toks: &[&str], i: usize) -> bool {
    let next = toks.get(i + 1).copied();
    !subject_unknown(toks, i) || next.is_some_and(is_time_word)
}

/// H3-13b: true when the question carries the predecessor frame — a
/// "who <past predicate> ... before <non-time word>" question that names a
/// successor (the answer is the holder whose relation ended when the
/// successor's began). `ordering_intent` excludes these; recall restores the
/// date sort for them when no predecessor hit materialises (no ended
/// candidate the question anchors to the successor).
pub fn predecessor_frame(text: &str) -> bool {
    let lower = text.to_lowercase();
    let toks: Vec<&str> = words(&lower).iter().map(|&(s, e)| &lower[s..e]).collect();
    for (i, tok) in toks.iter().enumerate() {
        if *tok == "before" && !before_is_sequence(&toks, i) {
            return true;
        }
    }
    false
}

/// True when the question asks how long something lasted ("how long",
/// "since when", "for how many", "duration").
pub fn duration_intent(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "how long",
        "since when",
        "for how many",
        "how many years",
        "how many months",
        "how many days",
        "how much time",
        "duration",
    ]
    .iter()
    .any(|phrase| has_phrase(&lower, phrase))
}

/// Calendar duration between two instants, in years and months ("3 years
/// 2 months"), or days when it is under a month.
pub fn duration(from: i64, to: i64, clock: &Clock) -> String {
    if to <= from {
        return "less than a day".to_string();
    }
    let off = clock.tz_offset_secs;
    let d1 = local_days(from, off);
    let d2 = local_days(to, off);
    let (y1, m1, day1) = civil_from_days(d1);
    let (y2, m2, day2) = civil_from_days(d2);
    let mut months = (y2 - y1) * 12 + i64::from(m2) - i64::from(m1);
    if day2 < day1 {
        months -= 1;
    }
    if months >= 12 {
        let years = months / 12;
        let rest = months % 12;
        return if rest == 0 {
            plural(years, "year")
        } else {
            format!("{} {}", plural(years, "year"), plural(rest, "month"))
        };
    }
    if months > 0 {
        return plural(months, "month");
    }
    let days = d2 - d1;
    if days <= 0 {
        "less than a day".to_string()
    } else {
        plural(days, "day")
    }
}

fn plural(n: i64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit}")
    } else {
        format!("{n} {unit}s")
    }
}

fn weekday_plural(tok: &str) -> bool {
    tok.strip_suffix('s')
        .is_some_and(|base| base.len() >= 4 && weekday_index(base).is_some())
}

/// A time reference a frame word points at ("before 2024", "before March",
/// "before Friday"): the question still orders by date, unlike "before
/// Mira", where that word is a successor.
fn is_time_word(tok: &str) -> bool {
    (!tok.is_empty() && tok.chars().all(|c| c.is_ascii_digit()))
        || month_index(tok).is_some()
        || weekday_index(tok).is_some()
        || matches!(
            tok,
            "yesterday" | "today" | "tomorrow" | "noon" | "midnight"
        )
}

/// True when the query asks about the past state of things ("used to",
/// "previously", "before", "formerly", "history", "changed", "did ... use").
pub fn history_intent(text: &str) -> bool {
    let lower = text.to_lowercase();
    for phrase in [
        "used to",
        "in the past",
        "at first",
        "in the beginning",
        "no longer",
        "former",
        "formerly",
    ] {
        if has_phrase(&lower, phrase) {
            return true;
        }
    }
    for word in [
        "previously",
        "formerly",
        "originally",
        "initially",
        "before",
        "earlier",
        "history",
        "changed",
        "change",
        "old",
        "anymore",
    ] {
        if has_phrase(&lower, word) {
            return true;
        }
    }
    // "did I use X": a past-tense auxiliary with a use-verb within a few words.
    let toks = words(&lower);
    let toks: Vec<&str> = toks.iter().map(|&(s, e)| &lower[s..e]).collect();
    for (i, tok) in toks.iter().enumerate() {
        if *tok == "did"
            && toks[i + 1..(i + 6).min(toks.len())].iter().any(|t| {
                matches!(
                    *t,
                    "use" | "used" | "lead" | "manage" | "review" | "work" | "live"
                )
            })
        {
            return true;
        }
    }
    past_state_intent(text)
}

/// Whether a question asks which value held before the current state.
pub fn past_state_intent(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "used to",
        "former",
        "formerly",
        "previously",
        "before",
        "in the past",
    ]
    .iter()
    .any(|phrase| has_phrase(&lower, phrase))
        || {
            let toks = words(&lower);
            toks.iter().enumerate().any(|(i, &(start, end))| {
                &lower[start..end] == "led"
                    && !toks.get(i + 1).is_some_and(|&(a, b)| &lower[a..b] == "by")
            })
        }
        || {
            // A relative clause "the launch that Mira led" names a past
            // predicate without a "before"/"used to" cue.
            let toks = words(&lower);
            toks.iter().enumerate().any(|(i, &(start, end))| {
                &lower[start..end] == "that"
                    && toks[i + 1..(i + 6).min(toks.len())].iter().enumerate().any(
                        |(j, &(a, b))| {
                            let next_idx = i + 1 + j + 1;
                            is_past_predicate(&lower[a..b])
                                && !toks
                                    .get(next_idx)
                                    .is_some_and(|&(c, d)| &lower[c..d] == "by")
                        },
                    )
            })
        }
        || {
            let toks = words(&lower);
            toks.iter().enumerate().any(|(i, &(start, end))| {
                matches!(&lower[start..end], "was" | "were")
                    && toks[i + 1..(i + 6).min(toks.len())]
                        .iter()
                        .any(|&(a, b)| &lower[a..b] == "when")
            })
        }
        || {
            let toks = words(&lower);
            toks.iter().enumerate().any(|(i, &(start, end))| {
                &lower[start..end] == "did"
                    && toks[i + 1..(i + 6).min(toks.len())].iter().any(|&(a, b)| {
                        matches!(
                            &lower[a..b],
                            "lead" | "manage" | "review" | "work" | "live" | "own" | "use"
                        )
                    })
            })
        }
}

/// YYYY-MM-DD in the clock's local offset.
pub fn fmt_date(ts: i64, clock: &Clock) -> String {
    let (y, m, d) = civil_from_days(local_days(ts, clock.tz_offset_secs));
    format!("{y:04}-{m:02}-{d:02}")
}

// --- civil calendar helpers -------------------------------------------------

fn local_days(ts: i64, off: i32) -> i64 {
    (ts + i64::from(off)).div_euclid(DAY)
}

fn day_start(days: i64, off: i32) -> i64 {
    days * DAY - i64::from(off)
}

fn day_window(days: i64, off: i32) -> (i64, i64) {
    (day_start(days, off), day_start(days + 1, off))
}

/// Monday = 0.
fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

fn week_window(days: i64, off: i32) -> (i64, i64) {
    let monday = days - weekday(days);
    (day_start(monday, off), day_start(monday + 7, off))
}

fn add_months(y: i64, m: u32, n: i64) -> (i64, u32) {
    let idx = y * 12 + i64::from(m) - 1 + n;
    (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    let (ny, nm) = add_months(y, m, 1);
    (days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)) as u32
}

fn month_window(y: i64, m: u32, off: i32) -> (i64, i64) {
    let (ny, nm) = add_months(y, m, 1);
    (
        day_start(days_from_civil(y, m, 1), off),
        day_start(days_from_civil(ny, nm, 1), off),
    )
}

fn year_window(y: i64, off: i32) -> (i64, i64) {
    (
        day_start(days_from_civil(y, 1, 1), off),
        day_start(days_from_civil(y + 1, 1, 1), off),
    )
}

/// The same local wall-clock time `n` calendar months earlier.
fn months_back(clock: &Clock, n: i64) -> i64 {
    let off = i64::from(clock.tz_offset_secs);
    let local = clock.now + off;
    let days = local.div_euclid(DAY);
    let secs = local.rem_euclid(DAY);
    let (y, m, d) = civil_from_days(days);
    let (ty, tm) = add_months(y, m, -n);
    let td = d.min(days_in_month(ty, tm));
    days_from_civil(ty, tm, td) * DAY + secs - off
}

// --- lexical helpers --------------------------------------------------------

/// Lowercase, commas to spaces, whitespace collapsed, trailing punctuation
/// dropped. Hyphens, slashes and colons survive for ISO forms.
fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for ch in s.chars() {
        if ch.is_whitespace() || ch == ',' {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.extend(ch.to_lowercase());
    }
    let out = out.trim_end_matches(|c: char| "?.!;:".contains(c));
    out.trim().to_string()
}

fn strip_lead(expr: &str) -> &str {
    for prep in ["in ", "on ", "during "] {
        if let Some(rest) = expr.strip_prefix(prep) {
            return rest.trim_start();
        }
    }
    expr
}

/// Byte spans of alphanumeric runs.
fn words(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (i, ch) in text.char_indices() {
        if ch.is_alphanumeric() {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            spans.push((s, i));
        }
    }
    if let Some(s) = start {
        spans.push((s, text.len()));
    }
    spans
}

fn has_phrase(hay: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let start = from + i;
        let end = start + needle.len();
        let before = hay[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after = hay[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = end;
    }
    false
}

// --- token parsers ----------------------------------------------------------

fn tz_offset(raw: Option<&str>) -> i32 {
    match raw {
        Some(r) => match parse_offset(r) {
            Some(offset) => offset,
            None => {
                // A named zone ("Europe/Berlin") is not a UTC offset; say so
                // instead of silently pretending it is UTC.
                static WARNED: std::sync::Once = std::sync::Once::new();
                WARNED.call_once(|| {
                    eprintln!(
                        "neocortex: NEOCORTEX_TZ='{r}' is not a UTC offset like +05:30; \
                         using the system local offset"
                    );
                });
                local_offset()
            }
        },
        None => local_offset(),
    }
}

/// The system's current UTC offset. SQLite's 'localtime' modifier wraps the C
/// library's localtime_r, so this needs no tz database of our own.
/// shortcut: sampled once per process, so a DST switch is seen after restart.
fn local_offset() -> i32 {
    static OFFSET: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        rusqlite::Connection::open_in_memory()
            .and_then(|c| {
                c.query_row(
                    "SELECT strftime('%s','now','localtime') - strftime('%s','now')",
                    [],
                    |r| r.get::<_, i64>(0),
                )
            })
            .map(|s| s as i32)
            .unwrap_or(0)
    })
}

fn parse_offset(s: &str) -> Option<i32> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("z") || s.eq_ignore_ascii_case("utc") {
        return Some(0);
    }
    let (sign, rest) = match *s.as_bytes().first()? {
        b'+' => (1, &s[1..]),
        b'-' => (-1, &s[1..]),
        _ => return None,
    };
    let (h, m) = match rest.split_once(':') {
        Some((h, m)) => (h, m),
        None if rest.len() == 4 => rest.split_at(2),
        None => (rest, "0"),
    };
    let h: i32 = h.parse().ok()?;
    let m: i32 = m.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(sign * (h * 3600 + m * 60))
}

fn parse_iso_date(s: &str) -> Option<(i64, u32, u32)> {
    let mut parts = s.split(['-', '/']);
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1000..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    if d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d))
}

fn parse_year_month(s: &str) -> Option<(i64, u32)> {
    let (y, m) = s.split_once('-')?;
    if y.len() != 4 || m.len() > 2 {
        return None;
    }
    let y: i64 = y.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if !(1000..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    Some((y, m))
}

/// Seconds into the local day plus an explicit zone when the text carries one.
fn parse_time(s: &str) -> Option<(i64, Option<i32>)> {
    let (body, zone) = if let Some(b) = s.strip_suffix('z') {
        (b, Some(0))
    } else if let Some(i) = s.rfind(['+', '-']) {
        (&s[..i], Some(parse_offset(&s[i..])?))
    } else {
        (s, None)
    };
    let mut parts = body.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = match parts.next() {
        Some(v) => v.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some() || h > 23 || m > 59 || sec > 59 {
        return None;
    }
    Some((h * 3600 + m * 60 + sec, zone))
}

/// ISO date or datetime from one or two tokens, as a unix instant.
fn iso_instant(toks: &[&str], off: i32) -> Option<i64> {
    let (date, time) = match toks {
        [date] => match date.split_once('t') {
            Some((d, t)) => (d, Some(t)),
            None => (*date, None),
        },
        [date, time] => (*date, Some(*time)),
        _ => return None,
    };
    let (y, m, d) = parse_iso_date(date)?;
    let (secs, zone) = match time {
        Some(t) => parse_time(t)?,
        None => (0, None),
    };
    Some(days_from_civil(y, m, d) * DAY + secs - i64::from(zone.unwrap_or(off)))
}

fn parse_day(tok: &str) -> Option<u32> {
    let digits = tok.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let d: u32 = digits.parse().ok()?;
    (1..=31).contains(&d).then_some(d)
}

fn parse_year(tok: &str) -> Option<i64> {
    if tok.len() != 4 || !tok.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y: i64 = tok.parse().ok()?;
    (1900..=2100).contains(&y).then_some(y)
}

fn num(tok: &str) -> Option<i64> {
    if let Ok(v) = tok.parse::<i64>() {
        return (1..=999).contains(&v).then_some(v);
    }
    Some(match tok {
        "a" | "an" | "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        _ => return None,
    })
}

fn month_index(tok: &str) -> Option<u32> {
    const FULL: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    const ABBR: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    if let Some(i) = FULL.iter().position(|n| *n == tok) {
        return Some(i as u32 + 1);
    }
    if tok == "sept" {
        return Some(9);
    }
    ABBR.iter().position(|n| *n == tok).map(|i| i as u32 + 1)
}

fn weekday_index(tok: &str) -> Option<i64> {
    const NAMES: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    NAMES.iter().position(|n| *n == tok).map(|i| i as i64)
}

#[derive(Clone, Copy)]
enum Unit {
    Day,
    Week,
    Month,
    Year,
}

fn unit(tok: &str) -> Option<Unit> {
    match tok {
        "day" | "days" => Some(Unit::Day),
        "week" | "weeks" => Some(Unit::Week),
        "month" | "months" => Some(Unit::Month),
        "year" | "years" => Some(Unit::Year),
        _ => None,
    }
}

// --- resolution -------------------------------------------------------------

fn resolve_range(expr: &str, clock: &Clock) -> Option<(i64, i64)> {
    let expr = expr.trim();
    // "in 3 days" is a future point, unlike a bare "3 days" (a duration).
    if let Some(rest) = expr.strip_prefix("in ") {
        if let [k, what] = rest.split_whitespace().collect::<Vec<_>>().as_slice() {
            if let (Some(k), Some(u)) = (num(k), unit(what)) {
                let off = clock.tz_offset_secs;
                let today = local_days(clock.now, off);
                let (y, m, _) = civil_from_days(today);
                return Some(match u {
                    Unit::Day => day_window(today + k, off),
                    Unit::Week => day_window(today + 7 * k, off),
                    Unit::Month => {
                        let (ny, nm) = add_months(y, m, k);
                        month_window(ny, nm, off)
                    }
                    Unit::Year => year_window(y + k, off),
                });
            }
        }
    }
    let expr = strip_lead(expr);
    if let Some(rest) = expr.strip_prefix("since ") {
        let (start, _) = resolve(rest, clock)?;
        return Some((start, FAR));
    }
    if let Some(rest) = expr.strip_prefix("after ") {
        let (_, end) = resolve(rest, clock)?;
        return Some((end, FAR));
    }
    for prefix in ["before ", "until "] {
        if let Some(rest) = expr.strip_prefix(prefix) {
            let (start, _) = resolve(rest, clock)?;
            return Some((NEAR, start));
        }
    }
    if let Some(rest) = expr.strip_prefix("between ") {
        let (a, b) = rest.split_once(" and ")?;
        let (start, _) = resolve(a.trim(), clock)?;
        let (_, end) = resolve(b.trim(), clock)?;
        return Some((start, end));
    }
    if let Some(rest) = expr.strip_prefix("from ") {
        let (a, b) = rest.split_once(" to ")?;
        let (start, _) = resolve(a.trim(), clock)?;
        let (_, end) = resolve(b.trim(), clock)?;
        return Some((start, end));
    }
    resolve(expr, clock)
}

fn resolve(expr: &str, clock: &Clock) -> Option<(i64, i64)> {
    let off = clock.tz_offset_secs;
    let today = local_days(clock.now, off);
    let (y, m, _) = civil_from_days(today);
    let wd = weekday(today);

    let fixed = match expr {
        "today" | "earlier today" | "this morning" | "this afternoon" | "tonight" => {
            Some(day_window(today, off))
        }
        "yesterday" | "last night" => Some(day_window(today - 1, off)),
        "tomorrow" => Some(day_window(today + 1, off)),
        "this week" => Some(week_window(today, off)),
        "last week" => Some(week_window(today - 7, off)),
        "next week" => Some(week_window(today + 7, off)),
        "this month" => Some(month_window(y, m, off)),
        "last month" => {
            let (py, pm) = add_months(y, m, -1);
            Some(month_window(py, pm, off))
        }
        "next month" => {
            let (ny, nm) = add_months(y, m, 1);
            Some(month_window(ny, nm, off))
        }
        "this year" => Some(year_window(y, off)),
        "last year" => Some(year_window(y - 1, off)),
        "next year" => Some(year_window(y + 1, off)),
        "past week" => Some((clock.now - 7 * DAY, clock.now)),
        "recently" | "lately" => Some((clock.now - 14 * DAY, clock.now)),
        _ => None,
    };
    if let Some(window) = fixed {
        return Some(window);
    }

    let toks: Vec<&str> = expr.split_whitespace().collect();
    let n = toks.len();

    if n == 1 {
        if let Some((yy, mm, dd)) = parse_iso_date(toks[0]) {
            return Some(day_window(days_from_civil(yy, mm, dd), off));
        }
    }
    if n <= 2 {
        if let Some(t) = iso_instant(&toks, off) {
            return Some((t, t + 1));
        }
    }

    if n == 1 {
        let tok = toks[0];
        if let Some((yy, mm)) = parse_year_month(tok) {
            return Some(month_window(yy, mm, off));
        }
        if let Some(yy) = parse_year(tok) {
            return Some(year_window(yy, off));
        }
        if let Some(mo) = month_index(tok) {
            let (my, mm) = if mo <= m { (y, mo) } else { (y - 1, mo) };
            return Some(month_window(my, mm, off));
        }
        if let Some(target) = weekday_index(tok) {
            return Some(day_window(today - (wd - target).rem_euclid(7), off));
        }
        return None;
    }

    if n == 2 {
        if toks[0] == "last" && month_index(toks[1]).is_some() {
            return resolve(toks[1], clock);
        }
        if let Some(target) = weekday_index(toks[1]) {
            let delta = match toks[0] {
                "last" => {
                    let d = (wd - target).rem_euclid(7);
                    if d == 0 {
                        7
                    } else {
                        d
                    }
                }
                "next" => {
                    let d = (target - wd).rem_euclid(7);
                    if d == 0 {
                        7
                    } else {
                        d
                    }
                }
                _ => (wd - target).rem_euclid(7),
            };
            let days = if toks[0] == "next" {
                today + delta
            } else {
                today - delta
            };
            return Some(day_window(days, off));
        }
        if let Some(q) = quarter_index(toks[0]) {
            if let Some(yy) = parse_year(toks[1]) {
                let first = (q - 1) * 3 + 1;
                let (ey, em) = add_months(yy, first, 3);
                return Some((
                    day_start(days_from_civil(yy, first, 1), off),
                    day_start(days_from_civil(ey, em, 1), off),
                ));
            }
        }
        if let Some(mo) = month_index(toks[0]) {
            if let Some(yy) = parse_year(toks[1]) {
                return Some(month_window(yy, mo, off));
            }
            if let Some(dd) = parse_day(toks[1]) {
                return most_recent_day(y, mo, dd, today, off);
            }
            return None;
        }
        if let (Some(dd), Some(mo)) = (parse_day(toks[0]), month_index(toks[1])) {
            return most_recent_day(y, mo, dd, today, off);
        }
        return None;
    }

    if n == 3 {
        if toks[2] == "ago" {
            if let (Some(k), Some(u)) = (num(toks[0]), unit(toks[1])) {
                return Some(match u {
                    Unit::Day => day_window(today - k, off),
                    Unit::Week => week_window(today - 7 * k, off),
                    Unit::Month => {
                        let (py, pm) = add_months(y, m, -k);
                        month_window(py, pm, off)
                    }
                    Unit::Year => year_window(y - k, off),
                });
            }
        }
        if toks[0] == "past" || toks[0] == "last" {
            if let (Some(k), Some(u)) = (num(toks[1]), unit(toks[2])) {
                return Some(match u {
                    Unit::Day => (clock.now - k * DAY, clock.now),
                    Unit::Week => (clock.now - 7 * k * DAY, clock.now),
                    Unit::Month => (months_back(clock, k), clock.now),
                    Unit::Year => (months_back(clock, 12 * k), clock.now),
                });
            }
        }
        if let (Some(dd), Some(mo), Some(yy)) = (
            parse_day(toks[0]),
            month_index(toks[1]),
            parse_year(toks[2]),
        ) {
            return month_day_window(yy, mo, dd, off);
        }
        if let Some(mo) = month_index(toks[0]) {
            if let (Some(dd), Some(yy)) = (parse_day(toks[1]), parse_year(toks[2])) {
                return month_day_window(yy, mo, dd, off);
            }
        }
        return None;
    }

    None
}

fn quarter_index(tok: &str) -> Option<u32> {
    match tok {
        "q1" => Some(1),
        "q2" => Some(2),
        "q3" => Some(3),
        "q4" => Some(4),
        _ => None,
    }
}

fn month_day_window(y: i64, m: u32, d: u32, off: i32) -> Option<(i64, i64)> {
    if d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some(day_window(days_from_civil(y, m, d), off))
}

/// Day-of-month in the most recent year where it is not in the future.
fn most_recent_day(y: i64, m: u32, d: u32, today: i64, off: i32) -> Option<(i64, i64)> {
    if d <= days_in_month(y, m) && days_from_civil(y, m, d) <= today {
        return Some(day_window(days_from_civil(y, m, d), off));
    }
    month_day_window(y - 1, m, d, off)
}

/// A bare 4-digit year or "may" is only an expression with a preposition
/// before it, so "port 2024 is open" and "you may want" stay untouched.
fn standalone_ok(expr: &str, prev: Option<&str>) -> bool {
    let toks: Vec<&str> = expr.split_whitespace().collect();
    let [tok] = toks.as_slice() else {
        return true;
    };
    let prep = prev.is_some_and(|p| {
        matches!(
            p.to_lowercase().as_str(),
            "in" | "on"
                | "during"
                | "since"
                | "before"
                | "after"
                | "of"
                | "until"
                | "between"
                | "from"
                | "to"
                | "and"
        )
    });
    if *tok == "may" || (tok.len() == 4 && tok.bytes().all(|b| b.is_ascii_digit())) {
        return prep;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-10-21T15:00:00Z, a Wednesday.
    const NOW: i64 = 1_792_594_800;
    /// 2026-10-21T22:00:00Z = 2026-10-22 03:30 at +05:30 (crosses midnight).
    const NOW_IST: i64 = 1_792_620_000;
    const FAR: i64 = i64::MAX / 2;
    const NEAR: i64 = i64::MIN / 2;

    fn utc() -> Clock {
        Clock {
            now: NOW,
            tz_offset_secs: 0,
        }
    }

    fn ist() -> Clock {
        Clock {
            now: NOW_IST,
            tz_offset_secs: 19_800,
        }
    }

    fn windows(clock: &Clock, cases: &[(&str, i64, i64)]) {
        for &(input, start, end) in cases {
            let got = parse_window(input, clock);
            assert_eq!(
                got.as_ref().map(|w| (w.start, w.end)),
                Some((start, end)),
                "parse_window({input:?})"
            );
        }
    }

    #[test]
    fn relative_days_and_periods() {
        windows(
            &utc(),
            &[
                ("today", 1_792_540_800, 1_792_627_200),
                ("  Today  ", 1_792_540_800, 1_792_627_200),
                ("yesterday", 1_792_454_400, 1_792_540_800),
                ("tomorrow", 1_792_627_200, 1_792_713_600),
                ("earlier today", 1_792_540_800, 1_792_627_200),
                ("this morning", 1_792_540_800, 1_792_627_200),
                ("tonight", 1_792_540_800, 1_792_627_200),
                ("last night", 1_792_454_400, 1_792_540_800),
                ("this week", 1_792_368_000, 1_792_972_800),
                ("last week", 1_791_763_200, 1_792_368_000),
                ("next week", 1_792_972_800, 1_793_577_600),
                ("this month", 1_790_812_800, 1_793_491_200),
                ("last month", 1_788_220_800, 1_790_812_800),
                ("next month", 1_793_491_200, 1_796_083_200),
                ("this year", 1_767_225_600, 1_798_761_600),
                ("last year", 1_735_689_600, 1_767_225_600),
                ("next year", 1_798_761_600, 1_830_297_600),
            ],
        );
    }

    #[test]
    fn rolling_windows() {
        windows(
            &utc(),
            &[
                ("past week", 1_791_990_000, NOW),
                ("last 7 days", 1_791_990_000, NOW),
                ("past 3 days", 1_792_335_600, NOW),
                ("past 2 weeks", 1_791_385_200, NOW),
                ("past 2 months", 1_787_324_400, NOW),
                ("recently", 1_791_385_200, NOW),
                ("lately", 1_791_385_200, NOW),
            ],
        );
    }

    #[test]
    fn n_units_ago() {
        windows(
            &utc(),
            &[
                ("3 days ago", 1_792_281_600, 1_792_368_000),
                ("three days ago", 1_792_281_600, 1_792_368_000),
                ("a week ago", 1_791_763_200, 1_792_368_000),
                ("2 weeks ago", 1_791_158_400, 1_791_763_200),
                ("3 months ago", 1_782_864_000, 1_785_542_400),
                ("2 years ago", 1_704_067_200, 1_735_689_600),
            ],
        );
    }

    #[test]
    fn rolling_month_clamps_short_months() {
        let clock = Clock {
            now: 1_774_958_400, // 2026-03-31T12:00:00Z
            tz_offset_secs: 0,
        };
        windows(&clock, &[("past 1 month", 1_772_280_000, 1_774_958_400)]);
    }

    #[test]
    fn weekdays() {
        windows(
            &utc(),
            &[
                ("Monday", 1_792_368_000, 1_792_454_400),
                ("on Monday", 1_792_368_000, 1_792_454_400),
                ("last Monday", 1_792_368_000, 1_792_454_400),
                ("next Monday", 1_792_972_800, 1_793_059_200),
                ("Wednesday", 1_792_540_800, 1_792_627_200),
                ("last Wednesday", 1_791_936_000, 1_792_022_400),
            ],
        );
    }

    #[test]
    fn months_and_days() {
        windows(
            &utc(),
            &[
                ("March", 1_772_323_200, 1_775_001_600),
                ("in March", 1_772_323_200, 1_775_001_600),
                ("December", 1_764_547_200, 1_767_225_600),
                ("March 2025", 1_740_787_200, 1_743_465_600),
                ("Mar 2025", 1_740_787_200, 1_743_465_600),
                ("2025-03", 1_740_787_200, 1_743_465_600),
                ("March 14", 1_773_446_400, 1_773_532_800),
                ("14 March", 1_773_446_400, 1_773_532_800),
                ("March 14th, 2026", 1_773_446_400, 1_773_532_800),
                ("March 14 2025", 1_741_910_400, 1_741_996_800),
                ("14 March 2026", 1_773_446_400, 1_773_532_800),
                ("2026-03-14", 1_773_446_400, 1_773_532_800),
            ],
        );
    }

    #[test]
    fn years_and_quarters() {
        windows(
            &utc(),
            &[
                ("in 2024", 1_704_067_200, 1_735_689_600),
                ("2024", 1_704_067_200, 1_735_689_600),
                ("during 2024", 1_704_067_200, 1_735_689_600),
                ("Q1 2026", 1_767_225_600, 1_775_001_600),
                ("q4 2026", 1_790_812_800, 1_798_761_600),
            ],
        );
    }

    #[test]
    fn ranges() {
        windows(
            &utc(),
            &[
                ("since 2026-01-01", 1_767_225_600, FAR),
                ("after 2026-01-01", 1_767_312_000, FAR),
                ("before March 2026", NEAR, 1_772_323_200),
                ("until 2026-03", NEAR, 1_772_323_200),
                ("between March 1 and March 5", 1_772_323_200, 1_772_755_200),
                (
                    "from 2026-01-01 to 2026-02-01",
                    1_767_225_600,
                    1_769_990_400,
                ),
            ],
        );
    }

    #[test]
    fn rejects_non_expressions() {
        for input in [
            "",
            "   ",
            "banana",
            "14/03/2026",
            "how do I configure Postgres 16",
            "port 2024 is open",
            "what is my favourite colour",
            "2026-13-40",
            "March 32",
        ] {
            assert_eq!(parse_window(input, &utc()), None, "parse_window({input:?})");
        }
    }

    #[test]
    fn local_offset_crosses_midnight() {
        windows(
            &ist(),
            &[
                ("today", 1_792_607_400, 1_792_693_800),
                ("yesterday", 1_792_521_000, 1_792_607_400),
                ("this week", 1_792_348_200, 1_792_953_000),
                ("3 days ago", 1_792_348_200, 1_792_434_600),
            ],
        );
        assert_eq!(fmt_date(NOW_IST, &ist()), "2026-10-22");
        assert_eq!(fmt_date(1_792_540_800, &ist()), "2026-10-21");
    }

    #[test]
    fn instants() {
        assert_eq!(parse_instant("1773484200", &utc()), Some(1_773_484_200));
        assert_eq!(parse_instant("2026-03-14", &utc()), Some(1_773_446_400));
        assert_eq!(
            parse_instant("2026-03-14T10:30", &utc()),
            Some(1_773_484_200)
        );
        assert_eq!(
            parse_instant("2026-03-14T10:30Z", &utc()),
            Some(1_773_484_200)
        );
        assert_eq!(
            parse_instant("2026-03-14 10:30:00", &utc()),
            Some(1_773_484_200)
        );
        assert_eq!(
            parse_instant("2026-03-14T10:30+05:30", &utc()),
            Some(1_773_464_400)
        );
        assert_eq!(
            parse_instant("2026-03-14T10:30", &ist()),
            Some(1_773_464_400)
        );
        assert_eq!(parse_instant("2026-03-14", &ist()), Some(1_773_426_600));
        assert_eq!(parse_instant("yesterday", &utc()), Some(1_792_454_400));
        assert_eq!(
            parse_instant("since 2026-01-01", &utc()),
            Some(1_767_225_600)
        );
        assert_eq!(parse_instant("March 2025", &utc()), Some(1_740_787_200));
        assert_eq!(parse_instant("nope", &utc()), None);
        assert_eq!(parse_instant("", &utc()), None);
    }

    #[test]
    fn finds_earliest_longest_expression() {
        let found: &[(&str, &str, i64, i64)] = &[
            (
                "what did I do last week?",
                "last week",
                1_791_763_200,
                1_792_368_000,
            ),
            (
                "memories since 2026-01-01 about rust",
                "since 2026-01-01",
                1_767_225_600,
                FAR,
            ),
            (
                "what did I say in March?",
                "in March",
                1_772_323_200,
                1_775_001_600,
            ),
            (
                "notes from yesterday",
                "yesterday",
                1_792_454_400,
                1_792_540_800,
            ),
            (
                "I moved to Berlin in 2024",
                "in 2024",
                1_704_067_200,
                1_735_689_600,
            ),
            (
                "what happened on Monday and last Tuesday",
                "on Monday",
                1_792_368_000,
                1_792_454_400,
            ),
            (
                "meetings between March 1 and March 5",
                "between March 1 and March 5",
                1_772_323_200,
                1_772_755_200,
            ),
            // earliest in the text wins, even when a later phrase starts earlier in time
            (
                "last week or in 2024",
                "last week",
                1_791_763_200,
                1_792_368_000,
            ),
        ];
        for &(text, matched, start, end) in found {
            let got = find_window(text, &utc());
            let got = got.as_ref().map(|w| (w.matched.as_str(), w.start, w.end));
            assert_eq!(got, Some((matched, start, end)), "find_window({text:?})");
        }
        for text in [
            "how do I configure Postgres 16",
            "port 2024 is open",
            "what is my favourite colour",
            "",
        ] {
            assert_eq!(find_window(text, &utc()), None, "find_window({text:?})");
        }
    }

    #[test]
    fn history_intent_words() {
        for text in [
            "what did I use to do",
            "previously I liked tea",
            "formerly at Acme",
            "what did I say before",
            "earlier you said Paris",
            "in the past we met weekly",
            "history of this project",
            "I changed jobs",
            "did my plan change",
            "my old address",
            "originally from Pune",
            "at first I hated it",
            "did I use Postgres",
            "no longer working there",
            "not interested anymore",
            "which trial did Tunde lead",
            "the trial that Tunde led",
            "who used to lead the trial",
            "who is the former lead",
            "who was leading when the trial ended",
        ] {
            assert!(history_intent(text), "history_intent({text:?})");
        }
        for text in [
            "what is my favourite colour",
            "where do I live",
            "how do I configure Postgres 16",
            "what is my name",
        ] {
            assert!(!history_intent(text), "history_intent({text:?})");
        }
    }

    #[test]
    fn civil_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 10, 21), 20_747);
        for y in 1900..=2100 {
            for m in 1..=12 {
                for d in 1..=28 {
                    let z = days_from_civil(y, m, d);
                    assert_eq!(civil_from_days(z), (y, m, d), "{y}-{m}-{d}");
                }
            }
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn tz_offsets() {
        assert_eq!(tz_offset(Some("+05:30")), 19_800);
        assert_eq!(tz_offset(Some("-08:00")), -28_800);
        assert_eq!(tz_offset(Some("+0530")), 19_800);
        assert_eq!(tz_offset(Some("+5")), 18_000);
        assert_eq!(tz_offset(Some("Z")), 0);
        assert_eq!(tz_offset(Some("utc")), 0);
        // An unparsable value falls back to the machine's local offset (and
        // warns) instead of silently meaning UTC. Compared to local_offset so
        // the test does not depend on the machine's zone.
        assert_eq!(tz_offset(Some("")), local_offset());
        assert_eq!(tz_offset(Some("Europe/Berlin")), local_offset());
        assert_eq!(tz_offset(None), local_offset());
    }

    #[test]
    fn plan_and_recurrence_cues() {
        for text in [
            "We will move to Lisbon.",
            "She is going to resign.",
            "They plan to visit Osaka.",
            "The team moves next month.",
            "We ship in 3 days.",
        ] {
            assert!(plan_intent(text, &utc()), "plan_intent({text:?})");
        }
        for text in [
            "Phoenix ships on 2027-06-15.",
            "Alice moved to Lisbon.",
            "The deadline moved to 2027-03-01.",
        ] {
            assert!(!plan_intent(text, &utc()), "plan_intent({text:?})");
        }
        for text in [
            "Team standup every Monday.",
            "The sync is weekly.",
            "Reports go out each month.",
            "Yoga on Tuesdays.",
            "We meet every other week.",
        ] {
            assert!(recurrence(text), "recurrence({text:?})");
        }
        for text in [
            "Alice moved to Lisbon in 2024.",
            "The report is ready.",
            "We met on Monday.",
        ] {
            assert!(!recurrence(text), "recurrence({text:?})");
        }
    }

    #[test]
    fn in_n_units_is_a_future_window() {
        let cases = [
            ("in 3 days", 1_792_800_000, 1_792_886_400),
            ("in two weeks", 1_793_750_400, 1_793_836_800),
        ];
        for (input, start, end) in cases {
            let got = parse_window(input, &utc());
            assert_eq!(
                got.as_ref().map(|w| (w.start, w.end)),
                Some((start, end)),
                "parse_window({input:?})"
            );
        }
        // A bare duration is not a date.
        assert_eq!(parse_window("3 days", &utc()), None);
    }

    #[test]
    fn future_window_only_returns_dates_after_now() {
        assert_eq!(
            future_window("We move in June 2027.", &utc()).map(|w| w.start),
            Some(1_811_808_000)
        );
        assert!(future_window("We moved in June 2020.", &utc()).is_none());
        assert!(future_window("next spring", &utc()).is_none());
    }

    #[test]
    fn durations_are_calendar_years_and_months() {
        let d = |a, b| duration(a, b, &utc());
        assert_eq!(d(day(2020, 1, 1), day(2023, 3, 1)), "3 years 2 months");
        assert_eq!(d(day(2020, 1, 1), day(2021, 1, 1)), "1 year");
        assert_eq!(d(day(2020, 1, 15), day(2020, 3, 14)), "1 month");
        assert_eq!(d(day(2020, 1, 1), day(2020, 1, 11)), "10 days");
        assert_eq!(d(day(2020, 1, 1), day(2020, 1, 1)), "less than a day");
    }

    #[test]
    fn ordering_and_duration_intent_phrases() {
        for text in [
            "what happened first, the move or the job?",
            "which came first",
            "what did she do before that",
            "what came after the move",
            "which one was earlier",
            "tell me the chronological order",
            "who was Ticket-101 assigned to initially",
            "who originally led the trial",
            "what did we use at first",
            "in the beginning who was on the team",
        ] {
            assert!(ordering_intent(text), "ordering_intent({text:?})");
        }
        for text in ["where does Alice live", "what is my favourite colour"] {
            assert!(!ordering_intent(text), "ordering_intent({text:?})");
        }
        // H3-13b: "before <successor>" is a predecessor frame, not a
        // sequence question; a date after "before" still orders.
        for text in [
            "who led the Birch launch before Noah Imani",
            "who used pnpm before yarn",
            "who owned the Orchid archive before Pavel Duran",
        ] {
            assert!(!ordering_intent(text), "ordering_intent({text:?})");
            assert!(predecessor_frame(text), "predecessor_frame({text:?})");
        }
        // A named subject with the object asked is a listing, not a holder
        // question: the date sort is the answer.
        for text in [
            "which tool did Cobalt use before yarn",
            "which project did Tessa Nakamura lead before Aspen refresh",
        ] {
            assert!(ordering_intent(text), "ordering_intent({text:?})");
            assert!(!predecessor_frame(text), "predecessor_frame({text:?})");
        }
        for text in [
            "who did I meet before 2024",
            "who did I meet before March",
            "who did I meet before Friday",
            "what did Mira Sol do before lunch",
        ] {
            assert!(ordering_intent(text), "ordering_intent({text:?})");
            assert!(!predecessor_frame(text), "predecessor_frame({text:?})");
        }
        // An object-asking shape ("which X came before Y") is an ordering
        // question: the answer is the list of things, oldest first, and no
        // handover boost is needed to find it.
        assert!(ordering_intent("which microscope came before the Krios"));
        assert!(!predecessor_frame("which microscope came before the Krios"));
        // Only "who <past predicate> ... before <successor>" asks for the
        // holder; a named subject with the object asked keeps the date sort.
        for text in [
            "who did Tessa Nakamura lead before Emil Sorensen",
            "which project did Tessa Nakamura lead before Aspen refresh",
        ] {
            assert!(ordering_intent(text), "ordering_intent({text:?})");
            assert!(!predecessor_frame(text), "predecessor_frame({text:?})");
        }
        for text in [
            "who did I meet before 2024",
            "who did I meet before March",
            "who did I meet before Friday",
        ] {
            assert!(ordering_intent(text), "ordering_intent({text:?})");
        }
        // Idioms and phrasal verbs are not sequence questions.
        for text in [
            "what breed is the dog that Noor looks after?",
            "who is Sofia's oldest friend?",
            "what does she sip first thing?",
        ] {
            assert!(!ordering_intent(text), "ordering_intent({text:?})");
        }
        for text in [
            "how long did Alice work at Acme?",
            "since when has she lived there?",
            "for how many years",
            "what is the duration",
        ] {
            assert!(duration_intent(text), "duration_intent({text:?})");
        }
        assert!(!duration_intent("where does Alice live"));
        assert!(wants_plans("what are our plans for Lisbon"));
        assert!(!wants_plans("where do we live"));
    }

    fn day(y: i64, m: u32, d: u32) -> i64 {
        days_from_civil(y, m, d) * DAY
    }

    #[test]
    fn relative_phrases_date_a_memory() {
        // 2026-10-21 is a Wednesday.
        let clock = utc();
        let cases: &[(&str, i64, i64)] = &[
            // the most recent such weekday strictly before today
            ("last Tuesday", 1_792_454_400, 1_792_540_800),
            ("last Wednesday", 1_791_936_000, 1_792_022_400),
            // N units ago is that exact day, not the start of its week or month
            ("two weeks ago", 1_791_331_200, 1_791_417_600),
            ("three days ago", 1_792_281_600, 1_792_368_000),
            ("twenty days ago", 1_790_812_800, 1_790_899_200),
            ("two months ago", 1_787_270_400, 1_787_356_800),
            // start of the period
            ("last month", 1_788_220_800, 1_790_812_800),
            ("last week", 1_791_763_200, 1_792_368_000),
            ("last year", 1_735_689_600, 1_767_225_600),
            ("this morning", 1_792_540_800, 1_792_627_200),
            ("this afternoon", 1_792_540_800, 1_792_627_200),
        ];
        for &(phrase, start, end) in cases {
            let got = text_dates(&format!("We met {phrase}."), &clock);
            assert_eq!(
                got.as_ref()
                    .and_then(|d| d.start.as_ref().map(|w| (w.start, w.end))),
                Some((start, end)),
                "text_dates({phrase:?})"
            );
        }
        // Precision first: vague or ambiguous phrases date nothing.
        for text in [
            "We met a while back.",
            "We met recently.",
            "We met the other day.",
            "We met last spring.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
    }

    #[test]
    fn relative_phrases_use_the_clock_offset() {
        // 2026-10-22 03:30 at +05:30, a Thursday.
        let clock = ist();
        let d = text_dates("We shipped two days ago.", &clock).unwrap();
        assert_eq!(d.start.unwrap().start, 1_792_434_600);
        // Thursday 2026-10-22 local; the Tuesday before it is 2026-10-20.
        let d = text_dates("The review happened last Tuesday.", &clock).unwrap();
        assert_eq!(d.start.unwrap().start, 1_792_434_600);
    }

    #[test]
    fn written_ranges_set_a_start_and_an_inclusive_end() {
        let clock = utc();
        let cases: &[(&str, i64, Option<i64>)] = &[
            (
                "The migration ran from 2026-07-06 to 2026-08-14.",
                1_783_296_000,
                Some(1_786_752_000),
            ),
            (
                "The offsite was 2026-09-07 to 2026-09-09.",
                1_788_739_200,
                Some(1_788_998_400),
            ),
            (
                "The offsite was 2026-09-07 - 2026-09-09.",
                1_788_739_200,
                Some(1_788_998_400),
            ),
            (
                "We froze the API from 2026-10-01 until 2026-10-15.",
                1_790_812_800,
                Some(1_792_108_800),
            ),
            (
                "The contract runs from 2026-01-01 until 2026-12-31.",
                1_767_225_600,
                Some(1_798_761_600),
            ),
            (
                "Meetings between March 1 and March 5.",
                1_772_323_200,
                Some(1_772_755_200),
            ),
            (
                "The migration ran from July 6 to August 14.",
                1_783_296_000,
                Some(1_786_752_000),
            ),
            // "until Y" states only the end; the start keeps today's rule.
            ("We froze the API until 2026-10-15.", 0, Some(1_792_108_800)),
        ];
        for &(text, start, end) in cases {
            let got = text_dates(text, &clock);
            let got_start = got
                .as_ref()
                .and_then(|d| d.start.as_ref().map(|w| w.start))
                .unwrap_or(0);
            assert_eq!(
                (got_start, got.as_ref().and_then(|d| d.end)),
                (start, end),
                "text_dates({text:?})"
            );
        }
        // Two unrelated dates stay ambiguous.
        assert_eq!(
            text_dates("Met on 2020-01-01 and again on 2021-02-02.", &clock),
            None
        );
    }

    #[test]
    fn single_unit_ago_phrases_date_a_memory() {
        // NOW is 2026-10-21; "N units ago" is that exact day, N = 1 included.
        let clock = utc();
        let cases: &[(&str, i64, i64)] = &[
            ("1 day ago", 1_792_454_400, 1_792_540_800),
            ("one day ago", 1_792_454_400, 1_792_540_800),
            ("1 week ago", 1_791_936_000, 1_792_022_400),
            ("one week ago", 1_791_936_000, 1_792_022_400),
            ("1 month ago", 1_789_948_800, 1_790_035_200),
            ("one month ago", 1_789_948_800, 1_790_035_200),
        ];
        for &(phrase, start, end) in cases {
            let got = text_dates(&format!("We shipped it {phrase}."), &clock);
            assert_eq!(
                got.as_ref()
                    .and_then(|d| d.start.as_ref().map(|w| (w.start, w.end))),
                Some((start, end)),
                "text_dates({phrase:?})"
            );
            assert_eq!(got.as_ref().map(|d| d.end), Some(None), "no range end");
        }
        // A hyphenated compound number is not "one day ago".
        assert_eq!(
            text_dates("We shipped it twenty-one days ago.", &clock),
            None
        );
    }

    #[test]
    fn bare_year_pairs_need_a_period_cue() {
        // A pair of four-digit numbers is a page/serial/sample list, not a
        // period, unless the sentence says it is one.
        let clock = utc();
        for text in [
            "The 1990 - 2000 data set was archived in the vault.",
            "Pages 1990 to 2010 of the ledger were torn at the archive.",
            "Serial numbers 2020 to 2030 were recalled by the vendor.",
            "The sample covers 2019 to 2021 data for the survey.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
        let cases: &[(&str, i64, i64)] = &[
            (
                "The survey ran from 1990 to 2000.",
                days_from_civil(1990, 1, 1) * DAY,
                days_from_civil(2001, 1, 1) * DAY,
            ),
            (
                "The project ran in 2019 to 2021.",
                days_from_civil(2019, 1, 1) * DAY,
                days_from_civil(2022, 1, 1) * DAY,
            ),
            (
                "The freeze lasted between 2020 and 2022.",
                days_from_civil(2020, 1, 1) * DAY,
                days_from_civil(2023, 1, 1) * DAY,
            ),
        ];
        for &(text, start, end) in cases {
            let got = text_dates(text, &clock);
            assert_eq!(
                got.as_ref().and_then(|d| d.start.as_ref().map(|w| w.start)),
                Some(start),
                "text_dates({text:?})"
            );
            assert_eq!(got.as_ref().and_then(|d| d.end), Some(end), "{text:?}");
        }
    }

    #[test]
    fn partitive_last_periods_date_nothing() {
        // "the last week of the sprint" is the final week, not last week.
        let clock = utc();
        for text in [
            "The last week of the sprint is for hardening only.",
            "The last month of the lease is paid in advance.",
            "The last year of the contract has a price cap.",
            "The last Tuesday of the month is a company holiday.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
        // The plain period phrase still dates the memory.
        assert!(text_dates("The last week was busy.", &clock).is_some());
    }

    #[test]
    fn weekday_pairs_are_schedules_not_finished_ranges() {
        // A weekday-to-weekday span is a weekly pattern; one finished interval
        // would mark a standing schedule [ended] within days.
        let clock = utc();
        for text in [
            "The clinic is open Tuesday to Thursday every week.",
            "Office hours Monday to Wednesday for the helpdesk team.",
            "The helpdesk is staffed Friday to Sunday each week.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
    }

    #[test]
    fn a_prefixed_weekday_pair_is_still_a_schedule() {
        // "from Monday to Friday" is the same standing schedule as
        // "Monday to Friday every week": one finished week would mark it
        // [ended] within days and hide it from later questions. Written on a
        // Friday, the pair resolves forward and used to be accepted.
        let clock = Clock {
            now: 1_793_361_600, // 2026-10-30T12:00:00Z, a Friday
            tz_offset_secs: 0,
        };
        for text in [
            "The office is open from Monday to Friday.",
            "Support is staffed from Monday to Friday.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
    }

    #[test]
    fn a_future_yearless_range_dates_nothing() {
        // NOW is 2026-10-21: "December 24 to January 2" is the upcoming
        // shutdown, not last year's. A yearless range in the future of now
        // is left undated instead of taking the previous year.
        let clock = utc();
        for text in [
            "The holiday shutdown is December 24 to January 2.",
            "The holiday shutdown runs from December 24 to January 2.",
            "We close November 20 to November 30 for the move.",
        ] {
            assert_eq!(text_dates(text, &clock), None, "text_dates({text:?})");
        }
        // A yearless range that has already started keeps its dates.
        assert!(
            text_dates("We ran from July 6 to August 14.", &clock).is_some(),
            "a past yearless range keeps its dates"
        );
    }

    #[test]
    fn a_declined_range_does_not_erase_a_single_date() {
        // The "1990 - 2000" decoy must not date the memory, but it must not
        // erase the independent "on 2026-07-06" either.
        let clock = utc();
        let d = text_dates(
            "We migrated on 2026-07-06; the archive holds 1990 - 2000 data.",
            &clock,
        )
        .expect("the independent date survives the declined range");
        assert_eq!(d.start.as_ref().map(|w| w.start), Some(1_783_296_000));
        assert_eq!(d.end, None);
        // With no other date the declined phrase still dates nothing.
        assert_eq!(
            text_dates("The archive holds 1990 - 2000 data.", &clock),
            None
        );
    }

    #[test]
    fn a_range_end_must_be_a_whole_date() {
        // "to 2026-10" is the cut end of "to 2026-10-10", not a month window.
        let clock = utc();
        assert_eq!(
            text_dates(
                "Project Fenix ran from 2026-10-20 to 2026-10-10 oddly.",
                &clock
            ),
            None
        );
    }

    #[test]
    fn whole_input_digits_are_unix_seconds_except_four_digit_years() {
        // Pre-2001 seconds used to be rejected (only v > 1e9 passed).
        assert_eq!(parse_instant("0", &utc()), Some(0));
        assert_eq!(parse_instant("7", &utc()), Some(7));
        assert_eq!(parse_instant("900", &utc()), Some(900));
        // 4 digits that are not a usable year are seconds, not a rejection.
        assert_eq!(parse_instant("1000", &utc()), Some(1000));
        assert_eq!(parse_instant("1773484200", &utc()), Some(1_773_484_200));
        // Four digits stay a year window.
        assert_eq!(
            parse_instant("2024", &utc()),
            Some(days_from_civil(2024, 1, 1) * DAY)
        );
    }
}
