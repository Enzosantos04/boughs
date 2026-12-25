use chrono::{DateTime, Utc};
use serde_json::Value;

/// From here on, the user may want to slow down.
pub const HIGH_PERCENT: f64 = 80.0;
const FIVE_HOURS: u32 = 5 * 60;
const SEVEN_DAYS: u32 = 7 * 24 * 60;

/// How much was used of one of the limits of an account, such as the 5-hour one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsageWindow {
    /// Length of the limit.
    pub minutes: u32,
    pub used_percent: f64,
    pub resets_at: DateTime<Utc>,
}

impl UsageWindow {
    pub fn is_high(&self) -> bool {
        self.used_percent >= HIGH_PERCENT
    }
}

/// A window and when the agent reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usage {
    pub window: UsageWindow,
    pub updated_at: DateTime<Utc>,
}

/// Reads what Claude Code sends to its status line. Empty without a
/// subscription, or before the first response of the session.
pub fn from_claude(status: &Value) -> Vec<UsageWindow> {
    let limits = &status["rate_limits"];
    [("five_hour", FIVE_HOURS), ("seven_day", SEVEN_DAYS)]
        .into_iter()
        .filter_map(|(name, minutes)| {
            let limit = &limits[name];
            window(minutes, &limit["used_percentage"], &limit["resets_at"])
        })
        .collect()
}

/// Reads the answer of Codex to `account/rateLimits/read`. The length of each
/// limit depends on the plan.
pub fn from_codex(result: &Value) -> Vec<UsageWindow> {
    let limits = &result["rateLimits"];
    ["primary", "secondary"]
        .into_iter()
        .filter_map(|name| {
            let limit = &limits[name];
            let minutes = limit["windowDurationMins"].as_u64()?.try_into().ok()?;
            window(minutes, &limit["usedPercent"], &limit["resetsAt"])
        })
        .collect()
}

fn window(minutes: u32, used_percent: &Value, resets_at: &Value) -> Option<UsageWindow> {
    Some(UsageWindow {
        minutes,
        used_percent: used_percent.as_f64()?.clamp(0.0, 100.0),
        resets_at: DateTime::from_timestamp(resets_at.as_i64()?, 0)?,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn summary(windows: &[UsageWindow]) -> Vec<(u32, f64, i64)> {
        let fields = |window: &UsageWindow| {
            let resets_at = window.resets_at.timestamp();
            (window.minutes, window.used_percent, resets_at)
        };
        windows.iter().map(fields).collect()
    }

    #[test]
    fn reads_the_limits_claude_reports() {
        let status = json!({ "rate_limits": {
            "five_hour": { "used_percentage": 23.5, "resets_at": 1_738_425_600 },
            "seven_day": { "used_percentage": 41, "resets_at": 1_738_857_600 },
        }});
        assert_eq!(
            summary(&from_claude(&status)),
            [(300, 23.5, 1_738_425_600), (10_080, 41.0, 1_738_857_600)]
        );
        // Each one may be missing.
        let status = json!({ "rate_limits": {
            "five_hour": { "used_percentage": null },
            "seven_day": { "used_percentage": 120, "resets_at": 1 },
        }});
        assert_eq!(summary(&from_claude(&status)), [(10_080, 100.0, 1)]);
        assert_eq!(from_claude(&json!({ "model": {} })), []);
    }

    #[test]
    fn reads_the_limits_codex_reports() {
        let result = json!({ "rateLimits": {
            "primary": { "usedPercent": 7, "windowDurationMins": 43_200, "resetsAt": 1_800_825_256 },
            "secondary": null,
        }});
        assert_eq!(
            summary(&from_codex(&result)),
            [(43_200, 7.0, 1_800_825_256)]
        );
        // Other plans have two limits.
        let result = json!({ "rateLimits": {
            "primary": { "usedPercent": 30, "windowDurationMins": 300, "resetsAt": 1 },
            "secondary": { "usedPercent": 5, "windowDurationMins": 10_080, "resetsAt": 2 },
        }});
        assert_eq!(
            summary(&from_codex(&result)),
            [(300, 30.0, 1), (10_080, 5.0, 2)]
        );
        assert_eq!(from_codex(&json!({ "rateLimits": {} })), []);
    }
}
