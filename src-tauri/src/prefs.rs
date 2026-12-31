//! User settings, kept as JSON in the app's config folder.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// How the user pays: API billing is real money; a subscription makes every figure an
/// API-equivalent estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Billing {
    Api,
    Subscription,
}

/// Local time window with no alerts, in minutes after midnight. May wrap past midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    pub start: u16,
    pub end: u16,
}

impl QuietHours {
    pub fn contains(&self, minute: u16) -> bool {
        if self.start <= self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }
}

pub const MIN_WAIT: u64 = 10;
pub const MAX_WAIT: u64 = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// Seconds a request waits in Lemnos before the agent asks in its terminal.
    pub wait_secs: u64,
    pub theme: Theme,
    pub pause_alerts: bool,
    pub quiet_hours: Option<QuietHours>,
    /// None until the user answers.
    pub billing: Option<Billing>,
    pub daily_cap_usd: Option<f64>,
    pub session_cap_usd: Option<f64>,
    /// Warn when spend reaches this percent of a cap.
    pub warn_pct: u8,
    /// Deny new permission requests once a cap is reached. Off unless the user turns it on.
    pub auto_deny_at_cap: bool,
    /// Phone alerts through an ntfy server. The only network use in Lemnos, off by default.
    pub ntfy: Ntfy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ntfy {
    pub enabled: bool,
    pub server: String,
    /// Anyone who knows the topic can read the alerts, so it starts long and random.
    pub topic: String,
}

impl Default for Ntfy {
    fn default() -> Self {
        Self {
            enabled: false,
            server: "https://ntfy.sh".into(),
            topic: random_topic(),
        }
    }
}

/// "lemnos-" and 24 random hex characters.
pub fn random_topic() -> String {
    let mut b = [0u8; 12];
    let _ = getrandom::fill(&mut b);
    format!(
        "lemnos-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            wait_secs: 30,
            theme: Theme::System,
            pause_alerts: false,
            quiet_hours: None,
            billing: None,
            daily_cap_usd: None,
            session_cap_usd: None,
            warn_pct: 80,
            auto_deny_at_cap: false,
            ntfy: Ntfy::default(),
        }
    }
}

impl Prefs {
    /// Brings values from the UI or an edited file into range.
    pub fn normalized(mut self) -> Self {
        let cap = |c: Option<f64>| c.filter(|v| v.is_finite() && *v > 0.0);
        self.wait_secs = self.wait_secs.clamp(MIN_WAIT, MAX_WAIT);
        self.warn_pct = self.warn_pct.clamp(1, 100);
        self.daily_cap_usd = cap(self.daily_cap_usd);
        self.session_cap_usd = cap(self.session_cap_usd);
        self.quiet_hours = self
            .quiet_hours
            .filter(|q| q.start < 1440 && q.end < 1440 && q.start != q.end);
        self.ntfy.server = self.ntfy.server.trim().trim_end_matches('/').to_owned();
        if !self.ntfy.server.starts_with("https://") {
            self.ntfy.server = Ntfy::default().server;
        }
        self.ntfy.topic = self
            .ntfy
            .topic
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        if self.ntfy.topic.is_empty() {
            self.ntfy.topic = random_topic();
        }
        self
    }

    /// The hook entry's own timeout: longer than the wait, so the agent never cuts it short.
    pub fn hook_timeout_secs(&self) -> u64 {
        self.wait_secs + 10
    }

    /// Why a new request should be denied for budget, if auto-deny is on and a cap is hit.
    pub fn over_cap(&self, today_usd: f64, session_usd: Option<f64>) -> Option<String> {
        if !self.auto_deny_at_cap {
            return None;
        }
        if let Some(cap) = self.daily_cap_usd
            && today_usd >= cap
        {
            return Some(format!(
                "Lemnos budget: today's cap of ${cap:.2} is reached (${today_usd:.2}). Raise it in Lemnos settings to continue."
            ));
        }
        match (self.session_cap_usd, session_usd) {
            (Some(cap), Some(spent)) if spent >= cap => Some(format!(
                "Lemnos budget: this session's cap of ${cap:.2} is reached (${spent:.2}). Raise it in Lemnos settings to continue."
            )),
            _ => None,
        }
    }
}

pub fn load(path: &std::path::Path) -> Prefs {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Prefs>(&s).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn save(path: &std::path::Path, p: &Prefs) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::patterns::write_atomic(path, &serde_json::to_string_pretty(p)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_brought_into_range() {
        let p = Prefs {
            wait_secs: 5,
            warn_pct: 0,
            daily_cap_usd: Some(-1.0),
            session_cap_usd: Some(f64::NAN),
            quiet_hours: Some(QuietHours { start: 60, end: 60 }),
            ..Prefs::default()
        }
        .normalized();
        assert_eq!((p.wait_secs, p.warn_pct), (10, 1));
        assert_eq!(
            (p.daily_cap_usd, p.session_cap_usd, p.quiet_hours),
            (None, None, None)
        );
        assert_eq!(
            Prefs {
                wait_secs: 999,
                ..Prefs::default()
            }
            .normalized()
            .wait_secs,
            300
        );
        assert_eq!(Prefs::default().hook_timeout_secs(), 40);
    }

    #[test]
    fn quiet_hours_wrap_past_midnight() {
        let night = QuietHours {
            start: 22 * 60,
            end: 8 * 60,
        };
        assert!(night.contains(23 * 60) && night.contains(0) && night.contains(7 * 60 + 59));
        assert!(!night.contains(8 * 60) && !night.contains(12 * 60));
        let lunch = QuietHours {
            start: 12 * 60,
            end: 13 * 60,
        };
        assert!(lunch.contains(12 * 60 + 30) && !lunch.contains(13 * 60));
    }

    #[test]
    fn caps_deny_only_when_auto_deny_is_on() {
        let mut p = Prefs {
            daily_cap_usd: Some(10.0),
            session_cap_usd: Some(2.0),
            ..Prefs::default()
        };
        assert_eq!(p.over_cap(50.0, Some(50.0)), None, "warn-only by default");
        p.auto_deny_at_cap = true;
        assert!(
            p.over_cap(10.0, None)
                .unwrap()
                .contains("today's cap of $10.00")
        );
        assert!(
            p.over_cap(3.0, Some(2.5))
                .unwrap()
                .contains("this session's cap")
        );
        assert_eq!(p.over_cap(3.0, Some(1.0)), None);
        assert_eq!(
            p.over_cap(3.0, None),
            None,
            "unpriced session is not denied"
        );
    }

    #[test]
    fn ntfy_defaults_to_a_long_random_topic_and_https_only() {
        let a = Prefs::default().ntfy;
        assert_eq!((a.enabled, a.server.as_str()), (false, "https://ntfy.sh"));
        assert!(a.topic.starts_with("lemnos-") && a.topic.len() == 31);
        assert_ne!(a.topic, Prefs::default().ntfy.topic);
        let mut p = Prefs::default();
        p.ntfy.server = "http://plain.example/".into();
        p.ntfy.topic = "my topic/../x".into();
        let p = p.normalized();
        assert_eq!(p.ntfy.server, "https://ntfy.sh", "plain http is refused");
        assert_eq!(p.ntfy.topic, "mytopicx");
        let mut q = Prefs::default();
        q.ntfy.server = "https://ntfy.example.org/".into();
        assert_eq!(q.normalized().ntfy.server, "https://ntfy.example.org");
    }

    #[test]
    fn missing_fields_use_defaults() {
        let p: Prefs = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!((p.theme, p.wait_secs, p.warn_pct), (Theme::Dark, 30, 80));
    }
}
