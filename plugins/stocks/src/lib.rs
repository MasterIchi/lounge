//! Stock prices: what each share or index costs now and how far it moved since the last close, as
//! a row of small tiles to read. The prices come from Yahoo Finance's chart data, which asks for
//! no key or account. The row's title credits it.
use lounge_plugin_sdk::{
    self as sdk, HttpRequest, Item, Kind, Manifest, RefreshContext, RowSpec, RowStyle, SettingKind,
    SettingSpec, host, t, tc,
};
use serde::Deserialize;

pub struct Stocks;

const SERVICE: &str = "Yahoo Finance";
const CHART: &str = "https://query1.finance.yahoo.com/v8/finance/chart/";
const ROW: &str = "prices";
/// The most symbols read from the setting.
const MOST: usize = 12;
/// What the row holds when no symbol is named: the large indexes of three continents.
const INDEXES: [&str; 5] = ["^GSPC", "^DJI", "^IXIC", "^FTSE", "^N225"];

impl sdk::Plugin for Stocks {
    sdk::locales!();

    fn manifest() -> Manifest {
        Manifest {
            id: "tv.lounge.stocks".into(),
            name: t!("Stock prices"),
            version: env!("CARGO_PKG_VERSION").into(),
            description: t!(
                "What the shares and indexes you follow cost now and how each moved since the last close, from Yahoo Finance."
            ),
            publisher_name: "Lounge".into(),
            kinds: vec![Kind::Content],
            fetch_hosts: vec!["query1.finance.yahoo.com".into()],
            refresh_minutes: 5,
            rows: vec![RowSpec {
                id: ROW.into(),
                title: t!("Stock prices from Yahoo Finance"),
                style: RowStyle::Compact,
            }],
            settings: vec![SettingSpec {
                key: "symbols".into(),
                label: t!("Symbols"),
                kind: SettingKind::Text,
                required: false,
                help: Some(t!(
                    "Tickers with commas between them, as in AAPL, MSFT, ^GSPC. Other markets add their exchange, as in VOD.L or SAP.DE. Left empty, five large indexes are shown."
                )),
                ..Default::default()
            }],
            homepage: Some("https://finance.yahoo.com".into()),
            ..Default::default()
        }
    }

    fn refresh(_ctx: &RefreshContext) -> Result<Vec<Item>, String> {
        let asked = asked(&host::setting("symbols").unwrap_or_default());
        let symbols: Vec<String> = if asked.is_empty() {
            INDEXES.iter().map(|s| s.to_string()).collect()
        } else {
            asked
        };
        let mut quotes = Vec::new();
        let mut failed = None;
        for symbol in &symbols {
            match quote(symbol) {
                Ok(Some(quote)) => quotes.push(quote),
                Ok(None) => sdk::warn!("Yahoo Finance knows no symbol \"{symbol}\""),
                Err(why) => failed = Some(why),
            }
        }
        if quotes.is_empty() {
            return Err(failed.unwrap_or_else(none_known));
        }
        sdk::info!("{} prices", quotes.len());
        Ok(tiles(&quotes))
    }
}

sdk::export_plugin!(Stocks);

/// The symbols the setting names, in its order, each once.
fn asked(setting: &str) -> Vec<String> {
    let mut symbols: Vec<String> = Vec::new();
    for name in setting
        .split([',', ';', '\n', ' '])
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let name = name.to_uppercase();
        if symbols.len() < MOST && !symbols.contains(&name) {
            symbols.push(name);
        }
    }
    symbols
}

fn none_known() -> String {
    t!(
        "{service} knows none of the symbols named in this plugin's settings. Use tickers with commas between them, as in AAPL, MSFT.",
        service = SERVICE
    )
}

#[derive(Deserialize)]
struct Answer {
    chart: Chart,
}

#[derive(Deserialize)]
struct Chart {
    #[serde(default)]
    result: Option<Vec<Result1>>,
}

#[derive(Deserialize)]
struct Result1 {
    meta: Meta,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Meta {
    symbol: String,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    short_name: Option<String>,
    #[serde(default)]
    long_name: Option<String>,
    #[serde(default)]
    regular_market_price: Option<f64>,
    #[serde(default)]
    chart_previous_close: Option<f64>,
    #[serde(default)]
    previous_close: Option<f64>,
}

/// One symbol's price. None when Yahoo Finance has no such symbol.
fn quote(symbol: &str) -> Result<Option<Meta>, String> {
    let url = format!("{CHART}{}?range=1d&interval=1d", encode(symbol));
    let response = sdk::fetch_online(
        SERVICE,
        &HttpRequest::get(&url).header("Accept", "application/json"),
    )?;
    if response.status == 404 {
        return Ok(None);
    }
    if !response.ok() {
        return Err(sdk::online_error(SERVICE, response.status));
    }
    let answer: Answer = serde_json::from_str(&response.body).map_err(|e| {
        sdk::warn!("{e}");
        sdk::unreadable(SERVICE, &url)
    })?;
    Ok(answer
        .chart
        .result
        .and_then(|mut r| {
            if r.is_empty() {
                None
            } else {
                Some(r.remove(0).meta)
            }
        })
        .filter(|meta| {
            meta.regular_market_price
                .is_some_and(|p| p.is_finite() && p >= 0.0)
        }))
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'=' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The row: a tile for each price, in the order named, read rather than opened.
fn tiles(quotes: &[Meta]) -> Vec<Item> {
    let count = quotes.len();
    quotes
        .iter()
        .enumerate()
        .map(|(i, meta)| {
            let cost = meta.regular_market_price.unwrap_or(0.0);
            let before = meta
                .chart_previous_close
                .or(meta.previous_close)
                .filter(|p| p.is_finite() && *p > 0.0);
            let moved = before.map(|before| (cost - before) / before * 100.0);
            Item {
                id: format!("stock:{}", meta.symbol),
                title: name(meta),
                subtitle: Some(reading(
                    cost,
                    moved,
                    &meta.symbol,
                    meta.currency.as_deref().unwrap_or(""),
                )),
                row: Some(ROW.into()),
                weight: (count - i) as i32,
                ..Default::default()
            }
        })
        .collect()
}

/// What a tile is called: the short name Yahoo gives, else the long one, else the symbol.
fn name(meta: &Meta) -> String {
    [&meta.short_name, &meta.long_name]
        .into_iter()
        .flatten()
        .map(|n| n.trim())
        .find(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| meta.symbol.clone())
}

/// A tile's second line: the price, then how far it moved since the last close.
fn reading(cost: f64, moved: Option<f64>, symbol: &str, currency: &str) -> String {
    let price = price(cost, symbol, currency);
    let Some(moved) = moved.filter(|moved| moved.is_finite()) else {
        return price;
    };
    let hundredths = (moved * 100.0).round() / 100.0;
    let direction = if hundredths > 0.0 {
        "+"
    } else if hundredths < 0.0 {
        "\u{2212}"
    } else {
        ""
    };
    // Translators: a price and how far it moved since the last close, as in "$195.30, −1.25%". {direction} is a plus or minus sign, or nothing.
    t!(
        "{price}, {direction}{change}%",
        price = price,
        direction = direction,
        change = sdk::words::decimal(hundredths.abs(), 2)
    )
}

/// A price with its currency's sign. An index is a number of points and has none, and a price
/// in pence is written in pounds.
fn price(cost: f64, symbol: &str, currency: &str) -> String {
    if symbol.starts_with('^') {
        return grouped(cost, 2);
    }
    let (cost, currency) = match currency {
        "GBp" | "GBX" => (cost / 100.0, "GBP"),
        "ZAc" | "ZAC" => (cost / 100.0, "ZAR"),
        "ILA" => (cost / 100.0, "ILS"),
        other => (cost, other),
    };
    let amount = grouped(cost, 2);
    let sign = match currency {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        "INR" => "₹",
        "KRW" => "₩",
        "CAD" => "C$",
        "AUD" => "A$",
        "HKD" => "HK$",
        "BRL" => "R$",
        "" => return amount,
        code => return format!("{amount}\u{a0}{code}"),
    };
    // Translators: how a price is written, as in $195.30. {sign} is the currency's sign and {amount} the number.
    tc!("price", "{sign}{amount}", sign = sign, amount = amount)
}

/// A number with `places` decimals, its thousands set off as the language does.
fn grouped(number: f64, places: usize) -> String {
    let written = sdk::words::decimal(number, places);
    let whole = written
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(written.len());
    let (digits, rest) = written.split_at(whole);
    // Translators: one thousand as the language writes it, such as 1.000 or 1 000. Prices set off their thousands the same way.
    let mark: String = tc!("a number", "1,000")
        .chars()
        .filter(|c| !c.is_ascii_digit())
        .collect();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&mark);
        }
        out.push(digit);
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Plugin;
    use sdk::testing::Host;

    fn chart(symbol: &str, name: &str, currency: &str, cost: f64, before: f64) -> String {
        format!(
            r#"{{"chart":{{"result":[{{"meta":{{"currency":"{currency}","symbol":"{symbol}","shortName":"{name}","regularMarketPrice":{cost},"chartPreviousClose":{before}}}}}],"error":null}}}}"#
        )
    }

    fn url(symbol: &str) -> String {
        format!("{CHART}{}?range=1d&interval=1d", encode(symbol))
    }

    fn lines(items: &[Item]) -> Vec<(&str, &str, &str)> {
        items
            .iter()
            .map(|i| {
                (
                    i.id.as_str(),
                    i.title.as_str(),
                    i.subtitle.as_deref().unwrap_or(""),
                )
            })
            .collect()
    }

    fn refresh() -> Result<Vec<Item>, String> {
        Stocks::refresh(&RefreshContext::default())
    }

    #[test]
    fn named_symbols_keep_their_order_and_say_how_far_they_moved() {
        let tv = Host::of::<Stocks>();
        tv.set("symbols", "aapl, VOD.L; aapl\n^GSPC");
        tv.answer(
            &url("AAPL"),
            &chart("AAPL", "Apple Inc.", "USD", 195.3, 197.77),
        );
        tv.answer(
            &url("VOD.L"),
            &chart("VOD.L", "VODAFONE GROUP PLC", "GBp", 7012.0, 7000.0),
        );
        tv.answer(
            &url("^GSPC"),
            &chart("^GSPC", "S&P 500", "USD", 6012.456, 6012.456),
        );
        let items = refresh().unwrap();
        assert_eq!(
            lines(&items),
            [
                ("stock:AAPL", "Apple Inc.", "$195.30, \u{2212}1.25%"),
                ("stock:VOD.L", "VODAFONE GROUP PLC", "£70.12, +0.17%"),
                ("stock:^GSPC", "S&P 500", "6,012.46, 0.00%"),
            ]
        );
        assert!(items.windows(2).all(|pair| pair[0].weight > pair[1].weight));
        assert!(
            items
                .iter()
                .all(|i| i.row.as_deref() == Some(ROW) && i.action.is_empty())
        );
        assert_eq!(tv.requests().len(), 3);
        assert!(tv.requests()[2].url.contains("%5EGSPC"));
    }

    #[test]
    fn with_no_symbols_named_the_row_holds_the_large_indexes() {
        let tv = Host::of::<Stocks>();
        for symbol in INDEXES {
            tv.answer(&url(symbol), &chart(symbol, symbol, "USD", 100.0, 100.0));
        }
        assert_eq!(refresh().unwrap().len(), INDEXES.len());
    }

    #[test]
    fn a_symbol_yahoo_does_not_know_is_left_out() {
        let tv = Host::of::<Stocks>();
        tv.set("symbols", "AAPL, NOPE");
        tv.answer(&url("AAPL"), &chart("AAPL", "Apple Inc.", "USD", 1.0, 1.0));
        tv.answer_with(
            "GET",
            &url("NOPE"),
            sdk::HttpResponse {
                status: 404,
                body: r#"{"chart":{"result":null,"error":{"code":"Not Found"}}}"#.into(),
                ..Default::default()
            },
        );
        assert_eq!(refresh().unwrap().len(), 1);
        assert!(tv.logs().iter().any(|l| l.contains("no symbol \"NOPE\"")));
    }

    #[test]
    fn when_nothing_is_known_the_settings_say_what_to_type() {
        let tv = Host::of::<Stocks>();
        tv.set("symbols", "NOPE");
        tv.answer_with(
            "GET",
            &url("NOPE"),
            sdk::HttpResponse {
                status: 404,
                ..Default::default()
            },
        );
        assert_eq!(refresh().unwrap_err(), none_known());
    }

    #[test]
    fn a_refusal_is_said_in_a_sentence() {
        let tv = Host::of::<Stocks>();
        tv.set("symbols", "AAPL");
        tv.answer_with(
            "GET",
            &url("AAPL"),
            sdk::HttpResponse {
                status: 429,
                ..Default::default()
            },
        );
        assert_eq!(
            refresh().unwrap_err(),
            "Yahoo Finance answered with error 429. Try again later."
        );
    }

    #[test]
    fn prices_are_written_with_their_currency() {
        assert_eq!(price(1234.5, "SAP.DE", "EUR"), "€1,234.50");
        assert_eq!(price(1234.5, "NESN.SW", "CHF"), "1,234.50\u{a0}CHF");
        assert_eq!(price(12.0, "X", ""), "12.00");
        assert_eq!(reading(10.0, None, "X", "USD"), "$10.00");
        let shipped = [Stocks::locales()];
        let said = |tag: &str| {
            sdk::words::in_language(tag, &shipped, || {
                reading(1234.5, Some(-1.0), "SAP.DE", "EUR")
            })
        };
        for (tag, _) in Stocks::locales() {
            let line = said(tag);
            assert!(
                line.contains("1") && line.chars().count() <= 24,
                "{tag}: {line}"
            );
        }
    }

    #[test]
    fn the_settings_are_read_forgivingly() {
        assert_eq!(
            asked(" aapl, msft ;AAPL\n\n^gspc,, "),
            ["AAPL", "MSFT", "^GSPC"]
        );
        let many: Vec<String> = (0..40).map(|n| format!("S{n}")).collect();
        assert_eq!(asked(&many.join(",")).len(), MOST);
    }

    #[test]
    fn the_manifest_is_sound() {
        let manifest = Stocks::manifest();
        manifest.validate().unwrap();
        assert!(manifest.allows_host(&sdk::host_of(CHART).unwrap()));
    }
}
