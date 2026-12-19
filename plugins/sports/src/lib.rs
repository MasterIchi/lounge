//! Scores: the games of the leagues you follow, those on now first, then those coming up and those
//! just finished, as a row of small tiles to read. From ESPN's public scoreboards, which ask for
//! no key or account. The row's title credits it.
use lounge_plugin_sdk::{
    self as sdk, HttpRequest, Item, Kind, Manifest, RefreshContext, RowSpec, RowStyle, SettingKind,
    SettingSpec, host, t, tc,
};
use serde::Deserialize;

pub struct Sports;

const SERVICE: &str = "ESPN";
const SCOREBOARD: &str = "https://site.api.espn.com/apis/site/v2/sports/";
const ROW: &str = "scores";
const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 24 * 60 * MINUTE_MS;
/// The most games the row holds.
const MOST: usize = 24;

/// A league ESPN keeps a scoreboard for: the names it is known by, and where its scoreboard is.
struct League {
    names: &'static [&'static str],
    path: &'static str,
}

const LEAGUES: [League; 16] = [
    League {
        names: &["nfl"],
        path: "football/nfl",
    },
    League {
        names: &["nba"],
        path: "basketball/nba",
    },
    League {
        names: &["wnba"],
        path: "basketball/wnba",
    },
    League {
        names: &["mlb"],
        path: "baseball/mlb",
    },
    League {
        names: &["nhl"],
        path: "hockey/nhl",
    },
    League {
        names: &["mls"],
        path: "soccer/usa.1",
    },
    League {
        names: &["premier league", "epl", "premier"],
        path: "soccer/eng.1",
    },
    League {
        names: &["la liga", "laliga"],
        path: "soccer/esp.1",
    },
    League {
        names: &["bundesliga"],
        path: "soccer/ger.1",
    },
    League {
        names: &["serie a"],
        path: "soccer/ita.1",
    },
    League {
        names: &["ligue 1"],
        path: "soccer/fra.1",
    },
    League {
        names: &["eredivisie"],
        path: "soccer/ned.1",
    },
    League {
        names: &["champions league", "ucl"],
        path: "soccer/uefa.champions",
    },
    League {
        names: &["europa league", "uel"],
        path: "soccer/uefa.europa",
    },
    League {
        names: &["college football", "ncaaf"],
        path: "football/college-football",
    },
    League {
        names: &["college basketball", "ncaab"],
        path: "basketball/mens-college-basketball",
    },
];

impl sdk::Plugin for Sports {
    sdk::locales!();

    fn manifest() -> Manifest {
        Manifest {
            id: "tv.lounge.sports".into(),
            name: t!("Scores"),
            version: env!("CARGO_PKG_VERSION").into(),
            description: t!(
                "The games in the leagues you follow: live scores, what's coming up and final results, from ESPN."
            ),
            publisher_name: "Lounge".into(),
            kinds: vec![Kind::Content],
            fetch_hosts: vec!["site.api.espn.com".into(), "a.espncdn.com".into()],
            refresh_minutes: 2,
            rows: vec![RowSpec {
                id: ROW.into(),
                title: t!("Scores from ESPN"),
                style: RowStyle::Compact,
            }],
            settings: vec![
                SettingSpec {
                    key: "leagues".into(),
                    label: t!("Leagues"),
                    kind: SettingKind::Text,
                    required: true,
                    default: Some("NBA, NFL, Premier League".into()),
                    help: Some(t!(
                        "With commas between them: NFL, NBA, WNBA, MLB, NHL, MLS, Premier League, La Liga, Bundesliga, Serie A, Ligue 1, Eredivisie, Champions League, Europa League, College Football, College Basketball."
                    )),
                    ..Default::default()
                },
                SettingSpec {
                    key: "teams".into(),
                    label: t!("Teams"),
                    kind: SettingKind::Text,
                    required: false,
                    help: Some(t!(
                        "Only these teams' games, with commas between them, as in Lakers, Arsenal. Left empty, every game is shown."
                    )),
                    ..Default::default()
                },
            ],
            homepage: Some("https://www.espn.com".into()),
            ..Default::default()
        }
    }

    fn refresh(ctx: &RefreshContext) -> Result<Vec<Item>, String> {
        let leagues = leagues(&host::setting("leagues").unwrap_or_default());
        if leagues.is_empty() {
            return Err(t!(
                "None of the leagues named in this plugin's settings is one it knows. Use names with commas between them, as in NBA, Premier League."
            ));
        }
        let teams = names(&host::setting("teams").unwrap_or_default());
        let mut games = Vec::new();
        let mut failed = None;
        for league in &leagues {
            match scoreboard(league) {
                Ok(found) => games.extend(found),
                Err(why) => failed = Some(why),
            }
        }
        if games.is_empty()
            && let Some(why) = failed
        {
            return Err(why);
        }
        games.retain(|game| {
            teams.is_empty()
                || game
                    .sides
                    .iter()
                    .any(|side| teams.iter().any(|team| side.answers_to(team)))
        });
        let clock = Clock {
            offset_ms: i64::from(host::utc_offset_minutes().unwrap_or(0)) * MINUTE_MS,
            clock_24h: host::clock_24h().unwrap_or(true),
        };
        sdk::info!("{} games", games.len());
        Ok(tiles(games, ctx.now_ms, &clock))
    }
}

sdk::export_plugin!(Sports);

/// The leagues the setting names, in its order, each once.
fn leagues(setting: &str) -> Vec<&'static League> {
    let mut found: Vec<&'static League> = Vec::new();
    for name in names(setting) {
        match LEAGUES
            .iter()
            .find(|league| league.names.contains(&name.as_str()))
        {
            Some(league) if !found.iter().any(|kept| kept.path == league.path) => {
                found.push(league)
            }
            Some(_) => {}
            None => sdk::warn!("no league called \"{name}\""),
        }
    }
    found
}

/// Names with commas between them, in lower case.
fn names(setting: &str) -> Vec<String> {
    setting
        .split([',', ';', '\n'])
        .map(|name| {
            name.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[derive(Deserialize)]
struct Board {
    #[serde(default)]
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Event {
    id: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    competitions: Vec<Competition>,
}

#[derive(Deserialize)]
struct Competition {
    #[serde(default)]
    competitors: Vec<Competitor>,
    #[serde(default)]
    status: Option<Status>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Competitor {
    #[serde(default)]
    home_away: String,
    #[serde(default)]
    score: Option<String>,
    team: Team,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Team {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    short_display_name: String,
    #[serde(default)]
    abbreviation: String,
    #[serde(default)]
    logo: Option<String>,
}

#[derive(Deserialize)]
struct Status {
    #[serde(rename = "type")]
    kind: StatusType,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusType {
    #[serde(default)]
    name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    short_detail: String,
}

/// Where a game stands.
#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Coming,
    /// On now, with ESPN's few words on how far along it is, as in "Q3 4:21" or "67'".
    Live(String),
    Over,
    Postponed,
    Cancelled,
}

#[derive(Clone, Debug)]
struct Side {
    team: Team,
    score: Option<String>,
}

impl Side {
    fn answers_to(&self, name: &str) -> bool {
        [
            &self.team.display_name,
            &self.team.short_display_name,
            &self.team.abbreviation,
        ]
        .iter()
        .any(|own| {
            let own = own.to_lowercase();
            !own.is_empty()
                && (own == name
                    || own.split_whitespace().any(|word| word == name)
                    || (name.len() > 3 && own.contains(name)))
        })
    }
}

#[derive(Clone, Debug)]
struct Game {
    id: String,
    start_ms: Option<i64>,
    stage: Stage,
    /// Away first, then home, as a scoreboard reads.
    sides: Vec<Side>,
}

fn scoreboard(league: &League) -> Result<Vec<Game>, String> {
    let url = format!("{SCOREBOARD}{}/scoreboard", league.path);
    let response = sdk::fetch_online(
        SERVICE,
        &HttpRequest::get(&url).header("Accept", "application/json"),
    )?;
    if !response.ok() {
        return Err(sdk::online_error(SERVICE, response.status));
    }
    let board: Board = serde_json::from_str(&response.body).map_err(|e| {
        sdk::warn!("{e}");
        sdk::unreadable(SERVICE, &url)
    })?;
    Ok(board.events.into_iter().filter_map(game).collect())
}

fn game(event: Event) -> Option<Game> {
    let competition = event.competitions.into_iter().next()?;
    let status = competition.status?.kind;
    let stage = match (status.name.as_str(), status.state.as_str()) {
        ("STATUS_POSTPONED", _) => Stage::Postponed,
        ("STATUS_CANCELED", _) => Stage::Cancelled,
        (_, "in") => Stage::Live(status.short_detail.trim().to_string()),
        (_, "post") => Stage::Over,
        _ => Stage::Coming,
    };
    if competition.competitors.len() != 2 {
        return None;
    }
    // A scoreboard reads away, then home.
    let mut sides: Vec<(bool, Side)> = competition
        .competitors
        .into_iter()
        .map(|c| {
            (
                c.home_away == "home",
                Side {
                    team: c.team,
                    score: c.score,
                },
            )
        })
        .collect();
    sides.sort_by_key(|(home, _)| *home);
    let sides = sides.into_iter().map(|(_, side)| side).collect();
    // An ESPN date may leave out the seconds, as in 2026-12-18T01:00Z.
    let start_ms = sdk::parse_iso8601(&event.date)
        .or_else(|| sdk::parse_iso8601(&event.date.replace('Z', ":00Z")));
    Some(Game {
        id: event.id,
        start_ms,
        stage,
        sides,
    })
}

/// The TV's clock, for saying when a game starts.
struct Clock {
    offset_ms: i64,
    clock_24h: bool,
}

/// The row: games on now first, then those coming up, soonest first, then those over, latest
/// first. Each is read rather than opened.
fn tiles(mut games: Vec<Game>, now_ms: i64, clock: &Clock) -> Vec<Item> {
    let rank = |game: &Game| match game.stage {
        Stage::Live(_) => 0,
        Stage::Coming => 1,
        Stage::Postponed => 2,
        Stage::Over => 3,
        Stage::Cancelled => 4,
    };
    games.sort_by_key(|game| {
        (
            rank(game),
            if rank(game) >= 3 {
                -game.start_ms.unwrap_or(0)
            } else {
                game.start_ms.unwrap_or(i64::MAX)
            },
        )
    });
    games.truncate(MOST);
    let count = games.len();
    games
        .iter()
        .enumerate()
        .map(|(i, game)| Item {
            id: format!("game:{}", game.id),
            title: line(game),
            subtitle: Some(when(game, now_ms, clock)),
            logo: game.sides[1]
                .team
                .logo
                .clone()
                .filter(|address| address.starts_with("https://")),
            row: Some(ROW.into()),
            weight: (count - i) as i32,
            ..Default::default()
        })
        .collect()
}

/// A tile's first line: the teams, and the score once there is one, as in "BOS 99 – 102 LAL".
fn line(game: &Game) -> String {
    let name = |side: &Side| {
        if side.team.abbreviation.is_empty() {
            side.team.short_display_name.clone()
        } else {
            side.team.abbreviation.clone()
        }
    };
    let (away, home) = (&game.sides[0], &game.sides[1]);
    match (&game.stage, &away.score, &home.score) {
        (Stage::Live(_) | Stage::Over, Some(a), Some(h)) => {
            format!("{} {a} \u{2013} {h} {}", name(away), name(home))
        }
        _ => format!("{} \u{2013} {}", name(away), name(home)),
    }
}

/// A tile's second line: how far along a game is, or when it starts.
fn when(game: &Game, now_ms: i64, clock: &Clock) -> String {
    match &game.stage {
        // Translators: a game being played now; {detail} is how far along it is, as in "Q3 4:21".
        Stage::Live(detail) if !detail.is_empty() => t!("Live, {detail}", detail = detail),
        Stage::Live(_) => t!("Live"),
        // Translators: a game that is over.
        Stage::Over => t!("Final"),
        Stage::Postponed => t!("Postponed"),
        Stage::Cancelled => t!("Cancelled"),
        Stage::Coming => {
            let Some(start) = game.start_ms else {
                return t!("Coming up");
            };
            let (day, today) = (
                (start + clock.offset_ms).div_euclid(DAY_MS),
                (now_ms + clock.offset_ms).div_euclid(DAY_MS),
            );
            let time = time_of_day(
                (start + clock.offset_ms).rem_euclid(DAY_MS) / MINUTE_MS,
                clock.clock_24h,
            );
            if day == today {
                return time;
            }
            // Translators: when a game starts on another day, as in "Sat, 19:30".
            tc!(
                "a day and time",
                "{day}, {time}",
                day = weekday(day),
                time = time
            )
        }
    }
}

/// A time of day as the TV's clock shows it: "19:30", or "7:30 pm" on a 12-hour clock.
fn time_of_day(minutes: i64, clock_24h: bool) -> String {
    let (hour, minute) = (minutes / 60, minutes % 60);
    if clock_24h {
        return format!("{hour:02}:{minute:02}");
    }
    let time = format!("{}:{minute:02}", (hour + 11) % 12 + 1);
    if hour < 12 {
        // Translators: a time before noon on a 12-hour clock, as in "9:30 am".
        tc!("before noon", "{time} am", time = time)
    } else {
        // Translators: a time from noon on, on a 12-hour clock, as in "3:30 pm".
        tc!("from noon", "{time} pm", time = time)
    }
}

/// A day's short name, from its number of days since 1 January 1970, a Thursday.
fn weekday(day: i64) -> String {
    match (day + 3).rem_euclid(7) {
        // Translators: a short name for Monday.
        0 => tc!("weekday", "Mon"),
        1 => tc!("weekday", "Tue"),
        2 => tc!("weekday", "Wed"),
        3 => tc!("weekday", "Thu"),
        4 => tc!("weekday", "Fri"),
        5 => tc!("weekday", "Sat"),
        _ => tc!("weekday", "Sun"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Plugin;
    use sdk::testing::Host;

    const NBA: &str = "https://site.api.espn.com/apis/site/v2/sports/basketball/nba/scoreboard";
    const EPL: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer/eng.1/scoreboard";
    /// Friday 18 December 2026, 12:00 UTC.
    const NOON: i64 = 1_797_595_200_000;

    fn event(
        id: &str,
        date: &str,
        state: &str,
        name: &str,
        detail: &str,
        home: (&str, &str),
        away: (&str, &str),
    ) -> String {
        let side = |at: &str, (abbr, score): (&str, &str)| {
            format!(
                r#"{{"homeAway":"{at}","score":"{score}","team":{{"displayName":"{abbr} Club","shortDisplayName":"{abbr}s","abbreviation":"{abbr}","logo":"https://a.espncdn.com/{abbr}.png"}}}}"#
            )
        };
        format!(
            r#"{{"id":"{id}","date":"{date}","competitions":[{{"competitors":[{},{}],"status":{{"type":{{"name":"{name}","state":"{state}","shortDetail":"{detail}"}}}}}}]}}"#,
            side("home", home),
            side("away", away)
        )
    }

    fn board(events: &[String]) -> String {
        format!(r#"{{"events":[{}]}}"#, events.join(","))
    }

    fn lines(items: &[Item]) -> Vec<(&str, &str)> {
        items
            .iter()
            .map(|i| (i.title.as_str(), i.subtitle.as_deref().unwrap_or("")))
            .collect()
    }

    fn at(now_ms: i64) -> Result<Vec<Item>, String> {
        Sports::refresh(&RefreshContext {
            now_ms,
            ..Default::default()
        })
    }

    #[test]
    fn games_on_now_come_first_then_those_coming_then_those_over() {
        let tv = Host::of::<Sports>();
        tv.set("leagues", "NBA, premier  league, nba, cricket")
            .utc_offset(60)
            .clock_24h(true);
        tv.answer(
            NBA,
            &board(&[
                event(
                    "1",
                    "2026-12-18T01:00Z",
                    "post",
                    "STATUS_FINAL",
                    "Final",
                    ("LAL", "102"),
                    ("BOS", "99"),
                ),
                event(
                    "2",
                    "2026-12-18T19:30Z",
                    "pre",
                    "STATUS_SCHEDULED",
                    "7:30 PM ET",
                    ("NYK", "0"),
                    ("MIA", "0"),
                ),
                event(
                    "3",
                    "2026-12-19T19:30Z",
                    "pre",
                    "STATUS_SCHEDULED",
                    "",
                    ("DEN", "0"),
                    ("PHX", "0"),
                ),
            ]),
        );
        tv.answer(
            EPL,
            &board(&[
                event(
                    "4",
                    "2026-12-18T11:00Z",
                    "in",
                    "STATUS_IN_PROGRESS",
                    "67'",
                    ("ARS", "2"),
                    ("CHE", "1"),
                ),
                event(
                    "5",
                    "2026-12-18T15:00Z",
                    "pre",
                    "STATUS_POSTPONED",
                    "",
                    ("LIV", "0"),
                    ("EVE", "0"),
                ),
            ]),
        );
        let items = at(NOON).unwrap();
        assert_eq!(
            lines(&items),
            [
                ("CHE 1 \u{2013} 2 ARS", "Live, 67'"),
                ("MIA \u{2013} NYK", "20:30"),
                ("PHX \u{2013} DEN", "Sat, 20:30"),
                ("EVE \u{2013} LIV", "Postponed"),
                ("BOS 99 \u{2013} 102 LAL", "Final")
            ]
        );
        assert!(items.windows(2).all(|pair| pair[0].weight > pair[1].weight));
        assert!(
            items
                .iter()
                .all(|i| i.row.as_deref() == Some(ROW) && i.action.is_empty())
        );
        assert_eq!(
            items[0].logo.as_deref(),
            Some("https://a.espncdn.com/ARS.png")
        );
        assert!(
            tv.logs()
                .iter()
                .any(|l| l.contains("no league called \"cricket\""))
        );
        assert_eq!(tv.requests().len(), 2);
    }

    #[test]
    fn named_teams_keep_only_their_games() {
        let tv = Host::of::<Sports>();
        tv.set("leagues", "nba").set("teams", "lal, Celtics");
        tv.answer(
            NBA,
            &board(&[
                event(
                    "1",
                    "2026-12-18T01:00Z",
                    "post",
                    "STATUS_FINAL",
                    "",
                    ("LAL", "1"),
                    ("BOS", "2"),
                ),
                event(
                    "2",
                    "2026-12-18T19:30Z",
                    "pre",
                    "",
                    "",
                    ("NYK", "0"),
                    ("MIA", "0"),
                ),
            ]),
        );
        assert_eq!(at(NOON).unwrap().len(), 1);
    }

    #[test]
    fn a_twelve_hour_clock_says_am_and_pm() {
        let tv = Host::of::<Sports>();
        tv.set("leagues", "nba").clock_24h(false);
        tv.answer(
            NBA,
            &board(&[event(
                "2",
                "2026-12-18T19:30Z",
                "pre",
                "",
                "",
                ("NYK", "0"),
                ("MIA", "0"),
            )]),
        );
        assert_eq!(lines(&at(NOON).unwrap()), [("MIA \u{2013} NYK", "7:30 pm")]);
    }

    #[test]
    fn unknown_leagues_say_what_to_type_and_a_refusal_is_said_in_a_sentence() {
        let tv = Host::of::<Sports>();
        tv.set("leagues", "cricket");
        assert!(at(NOON).unwrap_err().contains("NBA, Premier League"));
        tv.set("leagues", "nba");
        tv.answer_with(
            "GET",
            NBA,
            sdk::HttpResponse {
                status: 503,
                ..Default::default()
            },
        );
        assert_eq!(
            at(NOON).unwrap_err(),
            "ESPN answered with error 503. Try again later."
        );
    }

    #[test]
    fn every_language_names_the_days_and_fits_the_tile() {
        let shipped = [Sports::locales()];
        for (tag, _) in Sports::locales() {
            for day in 0..7 {
                let line = sdk::words::in_language(tag, &shipped, || {
                    tc!(
                        "a day and time",
                        "{day}, {time}",
                        day = weekday(day),
                        time = time_of_day(19 * 60 + 30, false)
                    )
                });
                assert!(line.chars().count() <= 22, "{tag}: {line}");
            }
        }
        assert_eq!(weekday(0), "Thu");
    }

    #[test]
    fn the_manifest_is_sound() {
        let manifest = Sports::manifest();
        manifest.validate().unwrap();
        assert!(manifest.allows_host(&sdk::host_of(SCOREBOARD).unwrap()));
        let help = manifest.settings[0].help.clone().unwrap();
        for league in &LEAGUES {
            assert!(
                help.to_lowercase().contains(league.names[0]),
                "{}",
                league.names[0]
            );
        }
    }
}
