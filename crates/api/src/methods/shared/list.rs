//! List envelopes: paged lists with their `@attr`, and weekly charts with their range.

use lfm_core::{Node, PageSpec, Paging, Params, Period};
use lfm_store::{Listing, Page, TimeRange};

/// Paging for top, loved and library lists. Last.fm's default page size is 50; past 1000 is
/// clamped.
const LIST_PAGING: PageSpec = PageSpec::new(50, 1000);

const DAY: u64 = 86_400;
pub(crate) const WEEK: u64 = 7 * DAY;

/// Sun 2005-02-13 12:00 UTC, where Last.fm's list starts for every user.
pub(crate) const FIRST_WEEK: u64 = 1_108_296_000;

/// Number of completed chart weeks, each ending on Sunday at noon UTC.
pub(crate) fn completed_weeks(now: u64) -> u64 {
    now.saturating_sub(FIRST_WEEK) / WEEK
}

/// Time can change a chart even if the listener hasn't added a play.
pub(crate) fn chart_time(method: &str, params: &Params, now: u64) -> u64 {
    match method {
        "user.getWeeklyChartList" => completed_weeks(now),
        "user.getWeeklyArtistChart" | "user.getWeeklyAlbumChart" | "user.getWeeklyTrackChart"
            if explicit_bounds(params).is_none() =>
        {
            now / DAY
        }
        "user.getTopArtists" | "user.getTopAlbums" | "user.getTopTracks"
            if Period::parse(params) != Period::Overall =>
        {
            now
        }
        _ => 0,
    }
}

/// The page a top, loved or library request asks for.
pub(crate) fn paging(params: &Params) -> Page {
    let paging = Paging::parse(params, LIST_PAGING);
    Page::new(paging.page, paging.limit)
}

/// JSON key orders of a list's `@attr`. Last.fm picks one by the number of items in the list
/// (now-playing included), whatever the method, `limit`, page or range; XML keeps one order.
const USUAL: &[&str] = &["user", "totalPages", "page", "perPage", "total"];
const TOTAL_FIRST: &[&str] = &["user", "totalPages", "page", "total", "perPage"];
const PER_PAGE_FIRST: &[&str] = &["perPage", "totalPages", "page", "user", "total"];
const USER_LAST: &[&str] = &["perPage", "totalPages", "page", "total", "user"];

/// The order for `items` items. From live `user.getRecentTracks` answers with `limit` 1 to 200
/// (every value) and 41 values up to 1000, cross-checked against 450 list answers of six
/// methods and ten users (2026-11-12/13). Ranges past 200 are sampled, not exhaustive.
fn attr_order(items: usize) -> &'static [&'static str] {
    match items {
        3..=5 | 8 | 20..=35 | 68..=131 | 516.. => TOTAL_FIRST,
        10 | 11 | 259 => USER_LAST,
        132..=258 => PER_PAGE_FIRST,
        _ => USUAL,
    }
}

/// The `@attr` of a paged list.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ListAttrs<'a> {
    user: &'a str,
    page: u32,
    per_page: u32,
    total_pages: u64,
    total: u64,
}

impl<'a> ListAttrs<'a> {
    /// The attributes of one page of a list that belongs to `user`.
    pub(crate) fn of<T>(user: &'a str, listing: &Listing<T>) -> Self {
        Self {
            user,
            page: listing.page.page,
            per_page: listing.page.limit,
            total_pages: listing.total_pages(),
            total: listing.total,
        }
    }
}

/// A paged list such as `<topartists user="…" page="1" perPage="50" totalPages="…" total="…">`.
///
/// In JSON the items are an array even when there is one or none; see [`list_root_collapsing`]
/// for the exception.
pub(crate) fn list_root(
    name: &'static str,
    item: &'static str,
    attrs: ListAttrs<'_>,
    items: impl IntoIterator<Item = Node>,
) -> Node {
    list_root_collapsing(name, attrs, items).array(item)
}

/// A paged list whose single item collapses to an object in JSON, as `library.getArtists` does.
pub(crate) fn list_root_collapsing(
    name: &'static str,
    attrs: ListAttrs<'_>,
    items: impl IntoIterator<Item = Node>,
) -> Node {
    let items: Vec<Node> = items.into_iter().collect();
    Node::new(name)
        .json_order(attr_order(items.len()))
        .attr("user", attrs.user.to_owned())
        .attr("page", attrs.page)
        .attr("perPage", attrs.per_page)
        .attr("totalPages", attrs.total_pages)
        .attr("total", attrs.total)
        .children(items)
}

/// The `from` and `to` of a history request: `from` inclusive and `to` exclusive, as observed
/// on recent tracks.
pub(crate) fn history_range(params: &Params) -> TimeRange {
    let bound = |name, default| {
        params
            .number(name)
            .map_or(default, |n| i64::try_from(n).unwrap_or(i64::MAX))
    };
    TimeRange::new(
        bound("from", TimeRange::ALL.from),
        bound("to", TimeRange::ALL.to),
    )
}

/// The range of a weekly chart and how `@attr` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WeeklyRange {
    /// `from` as the request gave it, or the default range's start.
    pub(crate) from: String,
    /// `to` as the request gave it, or the default range's end.
    pub(crate) to: String,
    /// The range charted, `to` exclusive.
    pub(crate) range: TimeRange,
}

fn explicit_bounds(params: &Params) -> Option<(&str, &str)> {
    let numeric = |name| {
        params
            .optional(name)
            .filter(|_| params.number(name).is_some())
    };
    numeric("from").zip(numeric("to"))
}

/// The chart range: `from` and `to` as given (off-grid values are accepted), or by default the
/// seven days ending at noon UTC of the day before `now`.
///
/// Observed: a request on Thu 2026-11-12 21:30 UTC without a range got Wed 2026-11-04 12:00 to
/// Wed 2026-11-11 12:00, which is not the last week of `user.getWeeklyChartList`. One sample
/// only; the rule may depend on the weekday.
pub(crate) fn weekly_range(params: &Params, now: u64) -> WeeklyRange {
    let given = explicit_bounds(params);
    let given = given.map(|(from, to)| (from.to_owned(), to.to_owned()));
    let (from, to) = given.unwrap_or_else(|| {
        let to = (now / DAY * DAY).saturating_sub(DAY / 2);
        (to.saturating_sub(WEEK).to_string(), to.to_string())
    });
    let bound = |text: &str| text.trim().parse::<i64>().unwrap_or(0);
    let range = TimeRange::new(bound(&from), bound(&to));
    WeeklyRange { from, to, range }
}

/// A weekly chart such as `<weeklyartistchart user="…" from="…" to="…">`. JSON orders the
/// `@attr` keys `from`, `user`, `to`.
pub(crate) fn chart_root(
    name: &'static str,
    item: &'static str,
    user: &str,
    range: &WeeklyRange,
    items: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new(name)
        .json_order(&["from", "user", "to"])
        .array(item)
        .attr("user", user.to_owned())
        .attr("from", range.from.clone())
        .attr("to", range.to.clone())
        .children(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attr_order_follows_the_item_count() {
        let samples = [
            (0, USUAL),
            (3, TOTAL_FIRST),
            (9, USUAL),
            (10, USER_LAST),
            (34, TOTAL_FIRST),
            (50, USUAL),
            (129, TOTAL_FIRST),
            (200, PER_PAGE_FIRST),
            (259, USER_LAST),
            (300, USUAL),
            (1000, TOTAL_FIRST),
        ];
        for (items, order) in samples {
            assert_eq!(attr_order(items), order, "{items} items");
        }
    }
}
