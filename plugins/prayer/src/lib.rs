//! Prayer times: today's five prayers and sunrise for a town you name, as a row of small tiles to
//! read, the next one marked. From AlAdhan, which asks for no key or account. Once the night
//! prayer has passed, the row shows tomorrow's.
use lounge_plugin_sdk::{
    self as sdk, HttpRequest, Item, Kind, Manifest, RefreshContext, RowSpec, RowStyle, SettingKind,
    SettingOption, SettingSpec, host, t, tc,
};
use serde::Deserialize;
use std::collections::BTreeMap;

pub struct Prayer;

const SERVICE: &str = "AlAdhan";
const TIMINGS: &str = "https://api.aladhan.com/v1/timingsByCity/";
const ROW: &str = "times";
const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 24 * 60 * MINUTE_MS;

/// The ways of working out the times AlAdhan knows, by its number for each.
const METHODS: [(&str, &str); 22] = [
    ("3", "Muslim World League"),
    ("2", "Islamic Society of North America"),
    ("1", "Islamic Sciences, Karachi"),
    ("4", "Umm Al-Qura, Makkah"),
    ("5", "Egyptian General Authority"),
    ("7", "University of Tehran"),
    ("8", "Gulf Region"),
    ("9", "Kuwait"),
    ("10", "Qatar"),
    ("11", "Majlis Ugama Islam Singapura"),
    ("12", "UOIF, France"),
    ("13", "Diyanet, Turkey"),
    ("14", "Muslims of Russia"),
    ("15", "Moonsighting Committee"),
    ("16", "Dubai"),
    ("17", "JAKIM, Malaysia"),
    ("18", "Tunisia"),
    ("19", "Algeria"),
    ("20", "KEMENAG, Indonesia"),
    ("21", "Morocco"),
    ("22", "Comunidade Islâmica de Lisboa"),
    ("23", "Ministry of Awqaf, Jordan"),
];

impl sdk::Plugin for Prayer {
    sdk::locales!();

    fn manifest() -> Manifest {
        Manifest {
            id: "tv.lounge.prayer".into(),
            name: t!("Prayer times"),
            version: env!("CARGO_PKG_VERSION").into(),
            description: t!(
                "Today's five prayers and sunrise for a town you name, the next one marked, from AlAdhan."
            ),
            publisher_name: "Lounge".into(),
            kinds: vec![Kind::Content],
            fetch_hosts: vec!["api.aladhan.com".into()],
            refresh_minutes: 10,
            rows: vec![RowSpec {
                id: ROW.into(),
                title: t!("Prayer times"),
                style: RowStyle::Compact,
            }],
            settings: vec![
                SettingSpec {
                    key: "city".into(),
                    label: t!("Town"),
                    kind: SettingKind::Text,
                    required: true,
                    help: Some(t!("As in London or Jakarta.")),
                    ..Default::default()
                },
                SettingSpec {
                    key: "country".into(),
                    label: t!("Country"),
                    kind: SettingKind::Text,
                    required: true,
                    help: Some(t!(
                        "Its name or its two-letter code, as in United Kingdom or GB."
                    )),
                    ..Default::default()
                },
                SettingSpec {
                    key: "method".into(),
                    label: t!("Calculation"),
                    kind: SettingKind::Choice,
                    options: METHODS
                        .iter()
                        .map(|(id, name)| SettingOption::new(*id, *name))
                        .collect(),
                    default: Some(METHODS[0].0.into()),
                    ..Default::default()
                },
                SettingSpec {
                    key: "school".into(),
                    label: t!("Asr"),
                    kind: SettingKind::Choice,
                    options: vec![
                        SettingOption::new("0", t!("Standard")),
                        SettingOption::new("1", t!("Hanafi")),
                    ],
                    default: Some("0".into()),
                    ..Default::default()
                },
            ],
            homepage: Some("https://aladhan.com".into()),
            ..Default::default()
        }
    }

    fn refresh(ctx: &RefreshContext) -> Result<Vec<Item>, String> {
        let city = host::required_setting("city", &t!("Town"))?;
        let country = host::required_setting("country", &t!("Country"))?;
        let method = host::setting("method")
            .filter(|m| METHODS.iter().any(|(id, _)| id == m))
            .unwrap_or_else(|| METHODS[0].0.into());
        let school = if host::setting("school").as_deref() == Some("1") {
            "1"
        } else {
            "0"
        };
        let offset_ms = i64::from(host::utc_offset_minutes().unwrap_or(0)) * MINUTE_MS;
        let today = (ctx.now_ms + offset_ms).div_euclid(DAY_MS);
        let mut times = timings(today, &city, &country, &method, school)?;
        // Once the night prayer has passed, tomorrow's times are the ones to come.
        if times.last().is_some_and(|time| time.at_ms <= ctx.now_ms) {
            times = timings(today + 1, &city, &country, &method, school)?;
        }
        Ok(tiles(&times, ctx.now_ms))
    }
}

sdk::export_plugin!(Prayer);

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    timings: BTreeMap<String, String>,
}

/// One of the day's times.
#[derive(Clone, Debug, PartialEq)]
struct Time {
    name: &'static str,
    at_ms: i64,
    /// The time of day where the town is, as in "05:42".
    shown: String,
}

/// The times shown, in AlAdhan's names, in the day's order.
const NAMES: [&str; 6] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];

fn timings(
    day: i64,
    city: &str,
    country: &str,
    method: &str,
    school: &str,
) -> Result<Vec<Time>, String> {
    let url = format!(
        "{TIMINGS}{}?city={}&country={}&method={method}&school={school}&iso8601=true",
        date(day),
        encode(city),
        encode(country)
    );
    let response = sdk::fetch_online(
        SERVICE,
        &HttpRequest::get(&url).header("Accept", "application/json"),
    )?;
    if response.status == 400 || response.status == 404 {
        return Err(t!(
            "{service} could not find that town. Check the town and country in this plugin's settings.",
            service = SERVICE
        ));
    }
    if !response.ok() {
        return Err(sdk::online_error(SERVICE, response.status));
    }
    let answer: Answer = serde_json::from_str(&response.body).map_err(|e| {
        sdk::warn!("{e}");
        sdk::unreadable(SERVICE, TIMINGS)
    })?;
    let times: Vec<Time> = NAMES
        .iter()
        .filter_map(|name| {
            let written = answer.data.timings.get(*name)?;
            Some(Time {
                name,
                at_ms: sdk::parse_iso8601(written)?,
                shown: written.get(11..16)?.to_string(),
            })
        })
        .collect();
    if times.len() != NAMES.len() {
        return Err(sdk::unreadable(SERVICE, TIMINGS));
    }
    Ok(times)
}

/// A day, as days since 1970, written as AlAdhan wants it: DD-MM-YYYY.
fn date(day: i64) -> String {
    // Howard Hinnant's days-to-civil.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}-{m:02}-{y}")
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The row: a tile for each time in the day's order, the next one marked.
fn tiles(times: &[Time], now_ms: i64) -> Vec<Item> {
    let next = times.iter().position(|time| time.at_ms > now_ms);
    let count = times.len();
    times
        .iter()
        .enumerate()
        .map(|(i, time)| Item {
            id: format!("time:{}", time.name.to_lowercase()),
            title: named(time.name),
            // Translators: the time of the next prayer, as in "12:05, next".
            subtitle: Some(if Some(i) == next {
                t!("{time}, next", time = time.shown.clone())
            } else {
                time.shown.clone()
            }),
            is_new: Some(i) == next,
            row: Some(ROW.into()),
            weight: (count - i) as i32,
            ..Default::default()
        })
        .collect()
}

/// A time's name as the language says it.
fn named(name: &str) -> String {
    match name {
        // Translators: the dawn prayer.
        "Fajr" => tc!("prayer", "Fajr"),
        "Sunrise" => tc!("prayer", "Sunrise"),
        // Translators: the midday prayer.
        "Dhuhr" => tc!("prayer", "Dhuhr"),
        // Translators: the afternoon prayer.
        "Asr" => tc!("prayer", "Asr"),
        // Translators: the sunset prayer.
        "Maghrib" => tc!("prayer", "Maghrib"),
        // Translators: the night prayer.
        _ => tc!("prayer", "Isha"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Plugin;
    use sdk::testing::Host;

    /// 18 December 2026, 12:00 UTC.
    const NOON: i64 = 1_797_595_200_000;

    fn day(date: &str, times: [&str; 6]) -> String {
        let mut timings: Vec<String> = NAMES
            .iter()
            .zip(times)
            .map(|(name, time)| format!(r#""{name}":"{date}T{time}:00+00:00""#))
            .collect();
        timings.push(r#""Midnight":"x""#.into());
        format!(
            r#"{{"code":200,"data":{{"timings":{{{}}}}}}}"#,
            timings.join(",")
        )
    }

    fn url(date: &str) -> String {
        format!(
            "{TIMINGS}{date}?city=London&country=United%20Kingdom&method=3&school=0&iso8601=true"
        )
    }

    fn lines(items: &[Item]) -> Vec<(&str, &str)> {
        items
            .iter()
            .map(|i| (i.title.as_str(), i.subtitle.as_deref().unwrap_or("")))
            .collect()
    }

    fn at(now_ms: i64) -> Result<Vec<Item>, String> {
        Prayer::refresh(&RefreshContext {
            now_ms,
            ..Default::default()
        })
    }

    #[test]
    fn today_s_times_come_in_order_with_the_next_one_marked() {
        let tv = Host::of::<Prayer>();
        tv.set("city", " London").set("country", "United Kingdom");
        tv.answer(
            &url("18-12-2026"),
            &day(
                "2026-12-18",
                ["06:20", "08:02", "12:05", "13:42", "15:53", "17:36"],
            ),
        );
        let items = at(NOON).unwrap();
        assert_eq!(
            lines(&items),
            [
                ("Fajr", "06:20"),
                ("Sunrise", "08:02"),
                ("Dhuhr", "12:05, next"),
                ("Asr", "13:42"),
                ("Maghrib", "15:53"),
                ("Isha", "17:36")
            ]
        );
        assert!(items[2].is_new && !items[1].is_new);
        assert!(items.windows(2).all(|pair| pair[0].weight > pair[1].weight));
        assert!(items.iter().all(|i| i.action.is_empty()));
    }

    #[test]
    fn after_the_night_prayer_the_row_shows_tomorrow() {
        let tv = Host::of::<Prayer>();
        tv.set("city", "London").set("country", "United Kingdom");
        tv.answer(
            &url("18-12-2026"),
            &day(
                "2026-12-18",
                ["06:20", "08:02", "12:05", "13:42", "15:53", "11:00"],
            ),
        );
        tv.answer(
            &url("19-12-2026"),
            &day(
                "2026-12-19",
                ["06:21", "08:03", "12:05", "13:43", "15:54", "17:37"],
            ),
        );
        assert_eq!(lines(&at(NOON).unwrap())[0], ("Fajr", "06:21, next"));
    }

    #[test]
    fn the_date_follows_the_tv_s_clock() {
        let tv = Host::of::<Prayer>();
        tv.set("city", "London")
            .set("country", "United Kingdom")
            .utc_offset(13 * 60);
        tv.answer(
            &url("19-12-2026"),
            &day(
                "2026-12-19",
                ["06:21", "08:03", "12:05", "13:43", "15:54", "17:37"],
            ),
        );
        assert_eq!(at(NOON).unwrap().len(), 6);
        assert_eq!(date(0), "01-01-1970");
        assert_eq!(date(21_243), "29-02-2028");
    }

    #[test]
    fn a_missing_town_or_unknown_one_is_said_plainly() {
        let tv = Host::of::<Prayer>();
        assert!(at(NOON).is_err());
        tv.set("city", "London").set("country", "United Kingdom");
        tv.answer_with(
            "GET",
            &url("18-12-2026"),
            sdk::HttpResponse {
                status: 400,
                ..Default::default()
            },
        );
        assert!(at(NOON).unwrap_err().contains("could not find that town"));
    }

    #[test]
    fn the_manifest_is_sound() {
        let manifest = Prayer::manifest();
        manifest.validate().unwrap();
        assert!(manifest.allows_host(&sdk::host_of(TIMINGS).unwrap()));
    }
}
