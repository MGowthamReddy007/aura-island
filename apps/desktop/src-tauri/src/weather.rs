use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use crate::rate_limiter::RateLimiter;
use crate::settings_store::{SettingsStore, WeatherConfig};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HourlyForecastPoint {
    pub label: String,
    pub temperature_c: f64,
    pub rain_chance_pct: u32,
    pub weather_code: u32,
    pub condition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub city: String,
    pub auto_location: bool,
    pub temperature_c: f64,
    pub apparent_c: f64,
    pub temp_max_c: f64,
    pub temp_min_c: f64,
    pub rain_chance_pct: u32,
    pub uv_index: f64,
    pub humidity: u32,
    pub wind_kmh: f64,
    pub condition: String,
    pub weather_code: u32,
    pub hourly: Vec<HourlyForecastPoint>,
}

pub fn describe_wmo_code(code: u32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 | 2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Foggy",
        51 | 53 | 55 => "Drizzle",
        61 | 63 | 65 => "Rain",
        71 | 73 | 75 => "Snow",
        80..=82 => "Rain showers",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

pub fn format_detected_city(city: Option<&str>, country_code: Option<&str>) -> String {
    match (
        city.map(str::trim).filter(|s| !s.is_empty()),
        country_code.map(str::trim).filter(|s| !s.is_empty()),
    ) {
        (Some(c), Some(cc)) => format!("{c}, {cc}"),
        (Some(c), None) => c.to_string(),
        _ => "Current Location".to_string(),
    }
}

#[derive(Deserialize)]
struct IpWhoIsResponse {
    success: Option<bool>,
    city: Option<String>,
    country_code: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
    hourly: Option<OpenMeteoHourly>,
    daily: Option<OpenMeteoDaily>,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    time: Option<String>,
    temperature_2m: f64,
    apparent_temperature: f64,
    relative_humidity_2m: u32,
    wind_speed_10m: f64,
    weather_code: u32,
}

#[derive(Deserialize)]
struct OpenMeteoHourly {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    precipitation_probability: Option<Vec<u32>>,
    weather_code: Vec<u32>,
}

#[derive(Deserialize)]
struct OpenMeteoDaily {
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
    precipitation_probability_max: Option<Vec<u32>>,
    uv_index_max: Option<Vec<f64>>,
}

#[derive(Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoItem>>,
}

#[derive(Deserialize)]
struct GeoItem {
    name: String,
    country: Option<String>,
    latitude: f64,
    longitude: f64,
}

async fn detect_location_via_ip(client: &reqwest::Client) -> Option<(String, f64, f64)> {
    let resp = client.get("https://ipwho.is/").send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let geo: IpWhoIsResponse = resp.json().await.ok()?;
    if geo.success == Some(false) {
        return None;
    }
    let lat = geo.latitude?;
    let lon = geo.longitude?;
    let label = format_detected_city(geo.city.as_deref(), geo.country_code.as_deref());
    Some((label, lat, lon))
}

#[tauri::command]
pub async fn fetch_weather(app: AppHandle) -> Result<WeatherSnapshot, String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("fetch_weather", 15, 60)?;
    }
    let mut cfg = {
        let store = app.state::<Arc<SettingsStore>>();
        store
            .get_preferences()
            .map(|p| p.weather_config)
            .unwrap_or_default()
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;

    if cfg.auto_location {
        if let Some((city, lat, lon)) = detect_location_via_ip(&client).await {
            cfg.city = city;
            cfg.latitude = lat;
            cfg.longitude = lon;

            let store = app.state::<Arc<SettingsStore>>();
            if let Ok(mut prefs) = store.get_preferences() {
                prefs.weather_config = cfg.clone();
                let _ = store.save_preferences(&prefs);
            }
        } else if cfg.city == "Detecting location..." {
            cfg.city = "Local area".to_string();
        }
    }

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code&hourly=temperature_2m,precipitation_probability,weather_code&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max&forecast_days=2&timezone=auto",
        cfg.latitude, cfg.longitude
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Weather fetch failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Weather service returned HTTP {}", resp.status()));
    }

    let parsed: OpenMeteoResponse = resp.json().await.map_err(|e| e.to_string())?;
    let current_hour_prefix = parsed
        .current
        .time
        .as_deref()
        .and_then(|t| t.get(..13))
        .unwrap_or("");

    let mut hourly = Vec::new();
    if let Some(h) = parsed.hourly {
        let mut start_idx = 0usize;
        if !current_hour_prefix.is_empty() {
            if let Some(pos) = h
                .time
                .iter()
                .position(|t| t.starts_with(current_hour_prefix))
            {
                start_idx = pos;
            }
        }
        for idx in start_idx..h.time.len() {
            if hourly.len() >= 6 {
                break;
            }
            let Some(&temp) = h.temperature_2m.get(idx) else {
                continue;
            };
            let Some(&code) = h.weather_code.get(idx) else {
                continue;
            };
            let rain = h
                .precipitation_probability
                .as_ref()
                .and_then(|v| v.get(idx))
                .copied()
                .unwrap_or(0);
            let raw_time = &h.time[idx];
            let label = if idx == start_idx {
                "Now".to_string()
            } else {
                raw_time
                    .split('T')
                    .nth(1)
                    .map(|t| t.chars().take(5).collect())
                    .unwrap_or_else(|| raw_time.clone())
            };
            hourly.push(HourlyForecastPoint {
                label,
                temperature_c: temp,
                rain_chance_pct: rain,
                weather_code: code,
                condition: describe_wmo_code(code).to_string(),
            });
        }
    }

    let temp_max_c = parsed
        .daily
        .as_ref()
        .and_then(|d| d.temperature_2m_max.first().copied())
        .unwrap_or(parsed.current.temperature_2m);
    let temp_min_c = parsed
        .daily
        .as_ref()
        .and_then(|d| d.temperature_2m_min.first().copied())
        .unwrap_or(parsed.current.temperature_2m);
    let rain_chance_pct = parsed
        .daily
        .as_ref()
        .and_then(|d| d.precipitation_probability_max.as_ref())
        .and_then(|v| v.first().copied())
        .unwrap_or(0);
    let uv_index = parsed
        .daily
        .as_ref()
        .and_then(|d| d.uv_index_max.as_ref())
        .and_then(|v| v.first().copied())
        .unwrap_or(0.0);

    Ok(WeatherSnapshot {
        city: cfg.city,
        auto_location: cfg.auto_location,
        temperature_c: parsed.current.temperature_2m,
        apparent_c: parsed.current.apparent_temperature,
        temp_max_c,
        temp_min_c,
        rain_chance_pct,
        uv_index,
        humidity: parsed.current.relative_humidity_2m,
        wind_kmh: parsed.current.wind_speed_10m,
        condition: describe_wmo_code(parsed.current.weather_code).to_string(),
        weather_code: parsed.current.weather_code,
        hourly,
    })
}

#[tauri::command]
pub async fn set_weather_city(
    app: AppHandle,
    city_query: String,
) -> Result<WeatherSnapshot, String> {
    let trimmed: String = city_query
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    if trimmed.is_empty() {
        return Err("Enter a city name".to_string());
    }
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("set_weather_city", 12, 60)?;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", trimmed.as_str()), ("count", "1")])
        .send()
        .await
        .map_err(|e| format!("City search failed: {e}"))?;

    let geo: GeoResponse = resp.json().await.map_err(|e| e.to_string())?;
    let first = geo
        .results
        .and_then(|mut r| {
            if r.is_empty() {
                None
            } else {
                Some(r.remove(0))
            }
        })
        .ok_or_else(|| format!("City '{trimmed}' not found"))?;

    let label = match first.country {
        Some(c) if !c.is_empty() => format!("{}, {}", first.name, c),
        _ => first.name,
    };

    {
        let store = app.state::<Arc<SettingsStore>>();
        let mut prefs = store.get_preferences()?;
        prefs.weather_config = WeatherConfig {
            auto_location: false,
            city: label,
            latitude: first.latitude,
            longitude: first.longitude,
            unit: prefs.weather_config.unit,
        };
        store.save_preferences(&prefs)?;
    }

    fetch_weather(app).await
}

#[tauri::command]
pub async fn set_weather_auto_location(app: AppHandle) -> Result<WeatherSnapshot, String> {
    {
        let store = app.state::<Arc<SettingsStore>>();
        let mut prefs = store.get_preferences()?;
        prefs.weather_config.auto_location = true;
        store.save_preferences(&prefs)?;
    }
    fetch_weather(app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wmo_weather_codes_map_to_plain_labels() {
        assert_eq!(describe_wmo_code(0), "Clear sky");
        assert_eq!(describe_wmo_code(63), "Rain");
        assert_eq!(describe_wmo_code(95), "Thunderstorm");
    }

    #[test]
    fn test_format_detected_city_handles_missing_fields() {
        assert_eq!(
            format_detected_city(Some("Hyderabad"), Some("IN")),
            "Hyderabad, IN"
        );
        assert_eq!(format_detected_city(Some("Paris"), None), "Paris");
        assert_eq!(format_detected_city(None, None), "Current Location");
    }
}
