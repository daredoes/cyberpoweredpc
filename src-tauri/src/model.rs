use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const DAY_SECONDS: i64 = 24 * 60 * 60;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Part {
    pub section: String,
    pub id: String,
    pub attr: Option<String>,
    pub name: String,
    pub required: bool,
    /// Other part ids that fill the same slot.
    #[serde(default)]
    pub alternatives: Vec<String>,
}

/// What the store page reports after the build is applied to one PC.
#[derive(Deserialize, Debug)]
pub struct Quote {
    pub title: String,
    pub price: f64,
    pub missing: Vec<String>,
    pub parts: BTreeMap<String, String>,
    pub selected: Vec<Part>,
}

/// One priced PC on one check. History is a list of these and is only appended to.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Record {
    pub time: i64,
    /// Time the build was saved; separates histories of different builds.
    pub build: i64,
    pub url: String,
    pub title: String,
    pub price: f64,
    pub parts: BTreeMap<String, String>,
    /// Chosen part ids, enough to configure the PC again.
    #[serde(default)]
    pub selected: Vec<Part>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct State {
    pub build: Vec<Part>,
    pub build_saved: i64,
    pub skipped: Vec<String>,
    pub last_run: i64,
}

pub fn is_due(state: &State, now: i64) -> bool {
    !state.build.is_empty() && now - state.last_run >= DAY_SECONDS
}

/// Every PC priced by one check of `build`, cheapest first.
pub fn check(history: &[Record], build: i64, time: i64) -> Vec<Record> {
    let mut found: Vec<Record> = history
        .iter()
        .filter(|r| r.build == build && r.time == time)
        .cloned()
        .collect();
    found.sort_by(|a, b| a.price.total_cmp(&b.price));
    found
}

/// The cheapest PC ever seen for `build`.
pub fn best(history: &[Record], build: i64) -> Option<Record> {
    history
        .iter()
        .filter(|r| r.build == build)
        .min_by(|a, b| a.price.total_cmp(&b.price))
        .cloned()
}

/// The cheapest PC of every check of `build`, oldest first.
pub fn trend(history: &[Record], build: i64) -> Vec<Record> {
    let mut lowest: BTreeMap<i64, &Record> = BTreeMap::new();
    for r in history.iter().filter(|r| r.build == build) {
        let best = lowest.entry(r.time).or_insert(r);
        if r.price < best.price {
            *best = r;
        }
    }
    lowest.into_values().cloned().collect()
}

fn cell(value: &str) -> String {
    // A leading =, +, - or @ makes spreadsheets run scraped text as a formula.
    let guard = if value.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

/// `url, date, title, amount`, then one column per part section.
pub fn to_csv(history: &[Record], date: impl Fn(i64) -> String) -> String {
    let mut sections: Vec<&String> = history.iter().flat_map(|r| r.parts.keys()).collect();
    sections.sort();
    sections.dedup();
    let mut head = vec!["url", "date", "title", "amount"];
    head.extend(sections.iter().map(|s| s.as_str()));
    let mut lines = vec![head.iter().map(|h| cell(h)).collect::<Vec<_>>().join(",")];
    for r in history {
        let mut row = vec![
            cell(&r.url),
            cell(&date(r.time)),
            cell(&r.title),
            format!("{:.2}", r.price),
        ];
        row.extend(
            sections
                .iter()
                .map(|s| cell(r.parts.get(*s).map_or("", String::as_str))),
        );
        lines.push(row.join(","));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(time: i64, build: i64, price: f64) -> Record {
        Record {
            time,
            build,
            url: "u".into(),
            title: "=t\"".into(),
            price,
            parts: BTreeMap::from([("CPU".into(), "x".into())]),
            selected: vec![],
        }
    }

    #[test]
    fn summarizes_one_build() {
        let history = [
            record(1, 1, 90.0),
            record(2, 1, 120.0),
            record(2, 1, 100.0),
            record(3, 2, 1.0),
        ];
        assert_eq!(
            check(&history, 1, 2)
                .iter()
                .map(|r| r.price)
                .collect::<Vec<_>>(),
            [100.0, 120.0]
        );
        assert_eq!(best(&history, 1).unwrap().price, 90.0);
        assert_eq!(
            trend(&history, 1)
                .iter()
                .map(|r| (r.time, r.price))
                .collect::<Vec<_>>(),
            [(1, 90.0), (2, 100.0)]
        );
    }

    #[test]
    fn due_once_a_day_with_a_build() {
        let mut state = State::default();
        assert!(!is_due(&state, DAY_SECONDS));
        state.build.push(Part {
            section: "CPU".into(),
            id: "a".into(),
            attr: None,
            name: "a".into(),
            required: true,
            alternatives: vec![],
        });
        assert!(is_due(&state, DAY_SECONDS));
        state.last_run = 10;
        assert!(!is_due(&state, DAY_SECONDS));
    }

    #[test]
    fn csv_escapes_scraped_text() {
        let csv = to_csv(&[record(1, 1, 5.0)], |_| "d".into());
        assert_eq!(
            csv,
            "\"url\",\"date\",\"title\",\"amount\",\"CPU\"\n\"u\",\"d\",\"'=t\"\"\",5.00,\"x\""
        );
    }
}
