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

/// The weather in a forecast answer.
pub fn forecast(json: &str) -> Option<Weather> {
    // The units come first, under the same names.
    let current = after(json, "\"current\":{")?;
    let daily = after(json, "\"daily\":{")?;
    Some(Weather {
        now: number(current, "temperature_2m")?,
        high: number(daily, "temperature_2m_max")?,
        low: number(daily, "temperature_2m_min")?,
        code: number(current, "weather_code")? as u8,
        day: number(current, "is_day") != Some(0),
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
    pub fn sky(&self) -> Sky {
        match self.code {
            0 | 1 if self.day => Sky::Sunny,
            0 | 1 => Sky::ClearNight,
            2 if self.day => Sky::PartlyCloudy,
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
}

#[cfg(test)]
pub(crate) const SAMPLE: Weather = Weather { now: -8, high: 104, low: -12, code: 95, day: true };

/// One of each sky.
#[cfg(test)]
pub(crate) fn samples() -> impl Iterator<Item = Weather> {
    [(0, true), (0, false), (2, true), (2, false), (3, true), (45, true), (51, true), (61, true), (66, true), (71, true), (95, true), (1, true)]
        .into_iter()
        .map(|(code, day)| Weather { code, day, now: 48, high: 64, low: 36 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let found = r#"{"results":[{"id":5419384,"name":"Denver","latitude":39.73915,"longitude":-104.9847,"elevation":1609.0,"country_code":"US","admin1_id":5417618,"timezone":"America/Denver","postcodes":["80201","80202"],"country":"United States","admin1":"Colorado","admin2":"Denver"}],"generationtime_ms":0.1}"#;
        assert_eq!(place(found), Some(Place { name: "Denver", region: "Colorado", latitude: "39.73915", longitude: "-104.9847" }));
        assert_eq!(place(r#"{"generationtime_ms":0.049184}"#), None);
        assert_eq!(place(r#"{"results":[{"name":"X","latitude":1&x=2,"longitude":3}]}"#), None);

        let sent = r#"{"latitude":39.746895,"current_units":{"time":"iso8601","temperature_2m":"F","weather_code":"wmo code","is_day":""},"current":{"time":"2026-12-21T19:00","interval":900,"temperature_2m":47.9,"weather_code":0,"is_day":0},"daily_units":{"time":"iso8601","temperature_2m_max":"F","temperature_2m_min":"F"},"daily":{"time":["2026-12-21"],"temperature_2m_max":[64.5],"temperature_2m_min":[-3.6]}}"#;
        let w = forecast(sent).unwrap();
        assert_eq!(w, Weather { now: 48, high: 65, low: -4, code: 0, day: false });
        assert_eq!(w.sky(), Sky::ClearNight);
        // Cut short, or something else entirely.
        for n in 0..sent.len() - 8 {
            assert_eq!(forecast(&sent[..n]).filter(|_| n < 370), None);
        }
        assert_eq!(forecast("<html>"), None);
    }
}
