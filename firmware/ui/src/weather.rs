/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The weather: reading Open-Meteo's answers (open-meteo.com).

/// The weather at the chosen place, temperatures in Fahrenheit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weather {
    pub now: i16,
    /// Today's.
    pub high: i16,
    pub low: i16,
    /// WMO weather code.
    code: u8,
    day: bool,
    /// The worst rain, snow or storm of the coming hours, when it is dry
    /// now: its code, and the hour (0 to 23) it starts.
    soon: Option<(u8, u8)>,
}

/// A place found by name or ZIP code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place<'a> {
    pub name: &'a str,
    /// State or province; may be empty.
    pub region: &'a str,
    /// As sent, to be sent back: checked to be plain numbers.
    pub latitude: &'a str,
    pub longitude: &'a str,
}

/// The first value of `key` in `json`: a number, a string, or the first of
/// a list of those. Enough for these answers, which have no escapes there.
fn value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let at = json.match_indices(key).find_map(|(i, _)| {
        let rest = json.get(..i)?.ends_with('"').then(|| json.get(i + key.len()..))??;
        rest.strip_prefix("\":")
    })?;
    let at = at.strip_prefix('[').unwrap_or(at);
    match at.strip_prefix('"') {
        Some(text) => text.split('"').next(),
        None => at.split([',', ']', '}']).next(),
    }
}

/// What follows `start`.
fn after<'a>(json: &'a str, start: &str) -> Option<&'a str> {
    json.split_once(start).map(|(_, rest)| rest)
}

fn number(json: &str, key: &str) -> Option<i16> {
    let v: f32 = value(json, key)?.parse().ok()?;
    Some((v + if v < 0.0 { -0.5 } else { 0.5 }) as i16)
}

/// The place in a geocoding answer; `None` when nothing was found.
pub fn place(json: &str) -> Option<Place<'_>> {
    let json = after(json, "\"results\":[")?;
    let degrees = |key| value(json, key).filter(|v| v.len() <= 12 && v.parse::<f32>().is_ok_and(f32::is_finite));
    Some(Place {
        name: value(json, "name")?,
        region: value(json, "admin1").unwrap_or(""),
        latitude: degrees("latitude")?,
        longitude: degrees("longitude")?,
    })
}

/// The first of the coming hours with the worst wet weather, if any.
fn coming(json: &str) -> Option<(u8, u8)> {
    let hourly = after(json, "\"hourly\":{")?;
    // "2026-12-21T19:00", local time: the first hour.
    let first: u8 = value(hourly, "time")?.get(11..13)?.parse().ok()?;
    // The National Weather Service's blend where it reaches: the usual model
    // misses snow that it sees.
    let codes = after(hourly, "\"weather_code_ncep_nbm_conus\":[").or_else(|| after(hourly, "\"weather_code\":["))?.split(']').next()?;
    let codes = codes.split(',').map(|c| c.parse::<u8>().unwrap_or(0));
    let mut worst = None;
    for (code, i) in codes.zip(0u8..24) {
        if code >= WET && worst.is_none_or(|(w, _)| sky(code, true) != sky(w, true) && code > w) {
            worst = Some((code, (first + i) % 24));
        }
    }
    worst
}

/// The weather in a forecast answer.
pub fn forecast(json: &str) -> Option<Weather> {
    // The units come first, under the same names.
    let current = after(json, "\"current\":{")?;
    let daily = after(json, "\"daily\":{")?;
    let code = number(current, "weather_code")? as u8;
    Some(Weather {
        now: number(current, "temperature_2m")?,
        // Named for the model when the answer holds two.
        high: number(daily, "temperature_2m_max").or_else(|| number(daily, "temperature_2m_max_best_match"))?,
        low: number(daily, "temperature_2m_min").or_else(|| number(daily, "temperature_2m_min_best_match"))?,
        code,
        day: number(current, "is_day") != Some(0),
        soon: if code < WET { coming(json) } else { None },
    })
}

/// What the sky looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Sunny,
    ClearNight,
    PartlyCloudy,
    PartlyCloudyNight,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    FreezingRain,
    Snow,
    Thunderstorm,
}

impl Weather {
    /// The sky to show: now, or the wet weather coming.
    pub fn sky(&self) -> Sky {
        sky(self.soon.map_or(self.code, |(code, _)| code), self.day)
    }

    /// The wet weather coming and the hour (0 to 23) it starts.
    pub fn soon(&self) -> Option<(&'static str, u8)> {
        let (_, hour) = self.soon?;
        let what = match self.sky() {
            Sky::Drizzle => "Drizzle",
            Sky::Rain => "Rain",
            Sky::FreezingRain => "Icy rain",
            Sky::Snow => "Snow",
            Sky::Thunderstorm => "Storm",
            _ => return None,
        };
        Some((what, hour))
    }
}

/// The lowest code of something falling.
const WET: u8 = 51;

fn sky(code: u8, day: bool) -> Sky {
    match code {
        0 | 1 if day => Sky::Sunny,
        0 | 1 => Sky::ClearNight,
        2 if day => Sky::PartlyCloudy,
        2 => Sky::PartlyCloudyNight,
        45 | 48 => Sky::Fog,
        51..=55 => Sky::Drizzle,
        61..=65 | 80..=82 => Sky::Rain,
        56 | 57 | 66 | 67 => Sky::FreezingRain,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Thunderstorm,
        _ => Sky::Cloudy,
    }
}

#[cfg(test)]
pub(crate) const SAMPLE: Weather = Weather { now: -12, high: 104, low: -14, code: 3, day: true, soon: Some((66, 22)) };

/// One of each sky.
#[cfg(test)]
pub(crate) fn samples() -> impl Iterator<Item = Weather> {
    [(0, true), (0, false), (2, true), (2, false), (3, true), (45, true), (51, true), (61, true), (66, true), (71, true), (95, true), (1, true)]
        .into_iter()
        .map(|(code, day)| Weather { code, day, now: 48, high: 64, low: 36, soon: (code == 1).then_some((73, 4)) })
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn answers() {
        let found = r#"{"results":[{"id":5419384,"name":"Denver","latitude":39.73915,"longitude":-104.9847,"elevation":1609.0,"country_code":"US","admin1_id":5417618,"timezone":"America/Denver","postcodes":["80201","80202"],"country":"United States","admin1":"Colorado","admin2":"Denver"}],"generationtime_ms":0.1}"#;
        assert_eq!(place(found), Some(Place { name: "Denver", region: "Colorado", latitude: "39.73915", longitude: "-104.9847" }));
        assert_eq!(place(r#"{"generationtime_ms":0.049184}"#), None);
        assert_eq!(place(r#"{"results":[{"name":"X","latitude":1&x=2,"longitude":3}]}"#), None);

        let sent = r#"{"latitude":39.746895,"current_units":{"time":"iso8601","temperature_2m":"F","weather_code":"wmo code","is_day":""},"current":{"time":"2026-12-21T19:00","interval":900,"temperature_2m":47.9,"weather_code":0,"is_day":0},"daily_units":{"time":"iso8601","temperature_2m_max":"F","temperature_2m_min":"F"},"daily":{"time":["2026-12-21"],"temperature_2m_max":[64.5],"temperature_2m_min":[-3.6]}}"#;
        let w = forecast(sent).unwrap();
        assert_eq!(w, Weather { now: 48, high: 65, low: -4, code: 0, day: false, soon: None });
        assert_eq!(w.sky(), Sky::ClearNight);
        // Clear now, snow after some drizzle: around midnight.
        let hourly = r#"{"hourly_units":{"time":"iso8601","weather_code":"wmo code"},"hourly":{"time":["2026-12-21T19:00","2026-12-21T20:00"],"weather_code":[0,3,51,51,71,75,73,3]},"#;
        let ahead = std::format!("{hourly}{}", &sent[1..]);
        let w = forecast(&ahead).unwrap();
        assert_eq!((w.sky(), w.soon()), (Sky::Snow, Some(("Snow", 23))));
        let past = ahead.replace("T19:00", "T21:00");
        assert_eq!(forecast(&past).unwrap().soon(), Some(("Snow", 1)));
        // Two models, as in most of the US.
        let two = r#"{"current":{"time":"2026-12-21T19:45","temperature_2m":31.4,"weather_code":0,"is_day":0},"hourly":{"time":["2026-12-21T19:00"],"weather_code_best_match":[3,0,0,0,0,0,1,3,3,3,3,3],"weather_code_ncep_nbm_conus":[2,1,1,1,0,0,0,1,2,71,73,71]},"daily":{"time":["2026-12-21"],"temperature_2m_max_best_match":[55.1],"temperature_2m_min_best_match":[30.2],"temperature_2m_max_ncep_nbm_conus":[54.0],"temperature_2m_min_ncep_nbm_conus":[29.0]}}"#;
        let w = forecast(two).unwrap();
        assert_eq!((w.now, w.high, w.low, w.sky(), w.soon()), (31, 55, 30, Sky::Snow, Some(("Snow", 4))));
        // Raining already: that is what shows.
        let w = forecast(&ahead.replace("\"weather_code\":0", "\"weather_code\":61")).unwrap();
        assert_eq!((w.sky(), w.soon()), (Sky::Rain, None));
        // Cut short, or something else entirely.
        for n in 0..sent.len() - 8 {
            assert_eq!(forecast(&sent[..n]).filter(|_| n < 370), None);
        }
        assert_eq!(forecast("<html>"), None);
    }
}
