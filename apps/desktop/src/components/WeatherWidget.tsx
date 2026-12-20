import { useEffect, useState } from "react";
import {
  Cloud,
  CloudFog,
  CloudLightning,
  CloudRain,
  CloudSnow,
  CloudSun,
  Droplets,
  MapPin,
  RefreshCw,
  Sun,
  Umbrella,
  Wind,
} from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

function WeatherIcon({ code, size = 20 }: { code: number; size?: number }) {
  if (code === 0) return <Sun size={size} aria-hidden="true" />;
  if (code === 1 || code === 2) return <CloudSun size={size} aria-hidden="true" />;
  if (code === 3) return <Cloud size={size} aria-hidden="true" />;
  if (code === 45 || code === 48) return <CloudFog size={size} aria-hidden="true" />;
  if ((code >= 51 && code <= 65) || (code >= 80 && code <= 82)) {
    return <CloudRain size={size} aria-hidden="true" />;
  }
  if (code >= 71 && code <= 75) return <CloudSnow size={size} aria-hidden="true" />;
  if (code >= 95) return <CloudLightning size={size} aria-hidden="true" />;
  return <CloudSun size={size} aria-hidden="true" />;
}

function moodClassForCode(code: number): string {
  if (code === 0 || code === 1) return "weather-hero--clear";
  if (code >= 95) return "weather-hero--storm";
  if ((code >= 51 && code <= 65) || (code >= 80 && code <= 82)) return "weather-hero--rain";
  if (code >= 71 && code <= 75) return "weather-hero--snow";
  return "weather-hero--cloudy";
}

function formatTemp(tempC: number, unit: "C" | "F"): string {
  const val = unit === "F" ? (tempC * 9) / 5 + 32 : tempC;
  return `${Math.round(val)}°`;
}

export function WeatherWidget() {
  const {
    weather,
    weatherError,
    refreshWeather,
    setWeatherCity,
    enableAutoWeatherLocation,
  } = useWorkspaceStore();
  const [cityInput, setCityInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [unit, setUnit] = useState<"C" | "F">("C");

  useEffect(() => {
    if (!weather && !weatherError) {
      void refreshWeather();
    }
  }, [refreshWeather, weather, weatherError]);

  const handleCitySearch = async () => {
    if (!cityInput.trim()) return;
    setBusy(true);
    const ok = await setWeatherCity(cityInput);
    setBusy(false);
    if (ok) setCityInput("");
  };

  const handleAutoDetect = async () => {
    setBusy(true);
    await enableAutoWeatherLocation();
    setBusy(false);
  };

  const hourly = weather?.hourly ?? [];

  return (
    <div className="widget-card weather-widget-card">
      <div className="shelf-toolbar">
        <div className="shelf-input-wrap">
          <MapPin size={12} className="shelf-icon" aria-hidden="true" />
          <input
            type="text"
            value={cityInput}
            onChange={(e) => setCityInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                void handleCitySearch();
              }
            }}
            placeholder="Search city (e.g. Hyderabad, London)..."
            aria-label="City name for weather"
            className="shelf-input"
            maxLength={80}
          />
          <button
            type="button"
            className="status-chip status-chip--primary"
            disabled={busy}
            onClick={() => void handleCitySearch()}
          >
            {busy ? "..." : "Set"}
          </button>
        </div>

        <button
          type="button"
          className="status-chip status-chip--btn aura-tabular"
          onClick={() => setUnit((u) => (u === "C" ? "F" : "C"))}
          title="Toggle Celsius / Fahrenheit"
        >
          °{unit}
        </button>

        <button
          type="button"
          className={`status-chip ${weather?.autoLocation ? "status-chip--primary" : "status-chip--btn"}`}
          disabled={busy}
          onClick={() => void handleAutoDetect()}
          title="Detect weather from your current location"
        >
          <MapPin size={10} aria-hidden="true" />
          <span>Auto</span>
        </button>

        <button
          type="button"
          className="status-chip status-chip--btn"
          aria-label="Refresh weather"
          onClick={() => void refreshWeather()}
        >
          <RefreshCw size={10} aria-hidden="true" />
        </button>
      </div>

      {weather ? (
        <div className="weather-content-grid">
          <div className={`weather-hero-card ${moodClassForCode(weather.weatherCode)}`}>
            <div className="weather-hero-left">
              <div className="weather-hero-icon">
                <WeatherIcon code={weather.weatherCode} size={32} />
              </div>
              <div>
                <div className="weather-hero-temp aura-tabular">
                  {formatTemp(weather.temperatureC, unit)}
                  <span className="weather-hero-unit">{unit}</span>
                </div>
                <div className="weather-hero-meta">
                  <span className="weather-city-name">{weather.city}</span>
                  <span className="weather-condition-pill">{weather.condition}</span>
                </div>
              </div>
            </div>

            <div className="weather-hero-stats aura-tabular">
              <div className="weather-stat-chip">
                <span className="weather-stat-label">Feels</span>
                <span>{formatTemp(weather.apparentC, unit)}</span>
              </div>
              <div className="weather-stat-chip">
                <span className="weather-stat-label">H / L</span>
                <span>
                  {formatTemp(weather.tempMaxC ?? weather.temperatureC, unit)} /{" "}
                  {formatTemp(weather.tempMinC ?? weather.temperatureC, unit)}
                </span>
              </div>
              <div className="weather-stat-chip">
                <Umbrella size={10} aria-hidden="true" />
                <span>{weather.rainChancePct ?? 0}%</span>
              </div>
              <div className="weather-stat-chip">
                <Droplets size={10} aria-hidden="true" />
                <span>{weather.humidity}%</span>
              </div>
              <div className="weather-stat-chip">
                <Wind size={10} aria-hidden="true" />
                <span>{Math.round(weather.windKmh)} km/h</span>
              </div>
              <div className="weather-stat-chip">
                <Sun size={10} aria-hidden="true" />
                <span>UV {Math.round(weather.uvIndex ?? 0)}</span>
              </div>
            </div>
          </div>

          {hourly.length > 0 && (
            <div className="weather-hourly-strip" aria-label="Next 6 hours forecast">
              {hourly.map((pt, idx) => (
                <div
                  key={`${pt.label}-${idx}`}
                  className={`weather-hour-pill ${idx === 0 ? "weather-hour-pill--now" : ""}`}
                >
                  <span className="weather-hour-label aura-tabular">{pt.label}</span>
                  <WeatherIcon code={pt.weatherCode} size={14} />
                  <span className="weather-hour-temp aura-tabular">
                    {formatTemp(pt.temperatureC, unit)}
                  </span>
                  {pt.rainChancePct > 0 && (
                    <span className="weather-hour-rain aura-tabular">
                      {pt.rainChancePct}%
                    </span>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      ) : (
        <div className="timer-empty">
          {weatherError ?? "Detecting your location and loading live forecast..."}
        </div>
      )}
    </div>
  );
}
