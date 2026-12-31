//! In-memory session state built from parser events, plus derived status and totals.

use crate::humanize::{self, excerpt, last_segment};
use crate::model::{
    Breakdown, Capabilities, Costs, DayCost, DebugInfo, Session, SessionDetail, Slice, Snapshot,
    Status, Subagent, Totals, Turn, Usage,
};
use crate::parser::Event;
use crate::pricing::Pricing;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// No new line for this long and the session is no longer "running".
pub const RUNNING_FOR: Duration = Duration::seconds(30);
/// No new line for this long and an idle session counts as "done".
pub const DONE_AFTER: Duration = Duration::minutes(30);
/** A main-thread tool call with no result for this long may be a permission prompt. */
pub const POSSIBLY_WAITING_AFTER: Duration = Duration::seconds(6);
const ACTIVITY_SECS: i64 = 60;
const MAX_TURNS: usize = 500;
const MAX_ACTIONS_PER_TURN: usize = 30;

#[derive(Default)]
struct Agg {
    project_path: Option<String>,
    model: Option<String>,
    started_at: Option<DateTime<Utc>>,
    last_activity_at: Option<DateTime<Utc>>,
    last_action: Option<String>,
    usage: Usage,
    /// Cost of each priced API response, at the time it was written, and its model.
    costs: Vec<(DateTime<Utc>, f64, String)>,
    unpriced: bool,
    unpriced_models: BTreeSet<String>,
    reported_cost: Option<f64>,
    context_tokens: Option<u64>,
    error: Option<String>,
    output_samples: VecDeque<(DateTime<Utc>, u64)>,
    subagents: BTreeSet<String>,
    subagent_costs: BTreeMap<String, f64>,
    turns: VecDeque<Turn>,
    title_user: Option<String>,
    title_ai: Option<String>,
    first_prompt: Option<String>,
    /// When the latest main-thread tool call was made, until its result arrives.
    open_tool_at: Option<DateTime<Utc>>,
    // context of the line being applied
    line_ts: Option<DateTime<Utc>>,
    line_sidechain: bool,
    line_agent: Option<String>,
}

impl Agg {
    /// The turn in progress. Transcripts that start mid-session get an implicit first turn.
    fn turn(&mut self) -> &mut Turn {
        if self.turns.is_empty() {
            self.turns.push_back(Turn {
                index: 1,
                started_at: self.line_ts,
                ..Turn::default()
            });
        }
        self.turns.back_mut().expect("just ensured a turn")
    }

    fn set_error(&mut self, message: String) {
        self.turn().error = Some(message.clone());
        self.error = Some(message);
    }
}

pub struct Store {
    pricing: Pricing,
    sessions: HashMap<String, Agg>,
    /// API responses already counted, across all sessions. A resumed or forked session
    /// copies earlier responses into its own transcript; only the first session pays for them.
    counted_messages: HashSet<String>,
    pub debug: DebugInfo,
    agent: &'static str,
    capabilities: Capabilities,
}

impl Store {
    pub fn new(pricing: Pricing) -> Self {
        Self {
            pricing,
            sessions: HashMap::new(),
            counted_messages: HashSet::new(),
            debug: DebugInfo::default(),
            agent: "unknown",
            capabilities: Capabilities::MONITOR_ONLY,
        }
    }

    /// Stamps every session from this store with the agent and what it supports.
    pub fn set_agent(&mut self, agent: &'static str, capabilities: Capabilities) {
        self.agent = agent;
        self.capabilities = capabilities;
    }

    pub fn clear(&mut self) {
        self.sessions.clear();
        self.counted_messages.clear();
        self.debug = DebugInfo::default();
    }

    /// Applies the events of one transcript line to session `key`.
    pub fn apply(&mut self, key: &str, events: Vec<Event>) {
        self.debug.lines += 1;
        let agg = self.sessions.entry(key.to_owned()).or_default();
        agg.line_ts = None;
        agg.line_sidechain = false;
        agg.line_agent = None;
        for ev in events {
            apply_event(&self.pricing, &mut self.counted_messages, agg, ev);
        }
        // After the events, so a prompt line extends the turn it starts, not the previous one.
        if let (Some(ts), Some(turn)) = (agg.line_ts, agg.turns.back_mut()) {
            turn.ended_at = Some(turn.ended_at.map_or(ts, |e| e.max(ts)));
        }
    }

    /// Records that a session's files changed at `now`, even before a timestamped line arrives.
    pub fn touch(&mut self, key: &str, now: DateTime<Utc>) {
        let agg = self.sessions.entry(key.to_owned()).or_default();
        agg.last_activity_at = Some(agg.last_activity_at.map_or(now, |t| t.max(now)));
    }

    pub fn session(&self, id: &str, now: DateTime<Utc>) -> Option<Session> {
        self.sessions.get(id).map(|a| to_session(self, id, a, now))
    }

    /// Every session read so far, with no time window.
    pub fn all_sessions(&self, now: DateTime<Utc>) -> Vec<Session> {
        self.sessions
            .iter()
            .map(|(id, a)| to_session(self, id, a, now))
            .collect()
    }

    pub fn detail(&self, id: &str, now: DateTime<Utc>) -> Option<SessionDetail> {
        let a = self.sessions.get(id)?;
        Some(SessionDetail {
            session: to_session(self, id, a, now),
            turns: a.turns.iter().cloned().collect(),
            subagents: a
                .subagents
                .iter()
                .map(|id| Subagent {
                    id: id.clone(),
                    cost_usd: a.subagent_costs.get(id).copied().unwrap_or(0.0),
                })
                .collect(),
        })
    }

    /// Sessions active within `window`, sorted by attention, plus spend totals for the
    /// calendar day, ISO week and month of `now` in its time zone.
    pub fn snapshot<Tz: TimeZone>(&self, now: DateTime<Tz>, window: Duration) -> Snapshot {
        let now_utc = now.with_timezone(&Utc);
        let tz = now.timezone();
        let today = now.date_naive();
        let week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);

        let mut totals = Totals::default();
        // [today, week, month] x [by project, by model]
        let mut split: [[BTreeMap<String, f64>; 2]; 3] = Default::default();
        let mut unpriced = BTreeSet::new();
        let mut by_day: BTreeMap<NaiveDate, f64> = BTreeMap::new();
        for agg in self.sessions.values() {
            totals.incomplete |= agg.unpriced;
            unpriced.extend(agg.unpriced_models.iter().cloned());
            let project = agg
                .project_path
                .as_deref()
                .map_or_else(|| "Unknown project".to_owned(), last_segment);
            for (ts, usd, model) in &agg.costs {
                let day = ts.with_timezone(&tz).date_naive();
                if day > today {
                    continue;
                }
                let periods = [day == today, day >= week_start, day >= month_start];
                for (i, _) in periods.iter().enumerate().filter(|(_, in_it)| **in_it) {
                    *split[i][0].entry(project.clone()).or_default() += usd;
                    let family = model_family(model).unwrap_or_else(|| model.clone());
                    *split[i][1].entry(family).or_default() += usd;
                }
                if periods[0] {
                    totals.today_usd += usd;
                }
                if periods[1] {
                    totals.week_usd += usd;
                }
                if periods[2] {
                    totals.month_usd += usd;
                    *by_day.entry(day).or_default() += usd;
                }
            }
        }
        let [today_split, week_split, month_split] = split.map(|[p, m]| Breakdown {
            by_project: largest_first(p),
            by_model: largest_first(m),
        });
        let costs = Costs {
            today: today_split,
            week: week_split,
            month: month_split,
            unpriced_models: unpriced.into_iter().collect(),
            daily: month_start
                .iter_days()
                .take_while(|d| *d <= today)
                .map(|d| DayCost {
                    date: d.format("%Y-%m-%d").to_string(),
                    usd: by_day.get(&d).copied().unwrap_or(0.0),
                })
                .collect(),
        };

        let mut sessions: Vec<Session> = self
            .sessions
            .iter()
            .filter(|(_, a)| a.last_activity_at.is_some_and(|t| now_utc - t <= window))
            .map(|(id, a)| to_session(self, id, a, now_utc))
            .collect();
        sessions.sort_by(|a, b| {
            a.status
                .attention_rank()
                .cmp(&b.status.attention_rank())
                .then(b.last_activity_at.cmp(&a.last_activity_at))
        });

        totals.sessions = sessions.len();
        totals.waiting = count(&sessions, Status::Waiting);
        totals.running = count(&sessions, Status::Running);
        totals.errors = count(&sessions, Status::Error);
        Snapshot {
            sessions,
            totals,
            costs,
            debug: self.debug.clone(),
        }
    }
}

fn count(sessions: &[Session], status: Status) -> usize {
    sessions.iter().filter(|s| s.status == status).count()
}

fn apply_event(pricing: &Pricing, counted: &mut HashSet<String>, agg: &mut Agg, ev: Event) {
    match ev {
        Event::Seen {
            ts,
            cwd,
            sidechain,
            agent_id,
        } => {
            agg.line_ts = Some(ts);
            agg.line_sidechain = sidechain;
            agg.line_agent = agent_id.clone().filter(|_| sidechain);
            agg.started_at = Some(agg.started_at.map_or(ts, |t| t.min(ts)));
            agg.last_activity_at = Some(agg.last_activity_at.map_or(ts, |t| t.max(ts)));
            if let Some(id) = agent_id.filter(|_| sidechain) {
                agg.subagents.insert(id);
            }
            if !sidechain && cwd.is_some() {
                agg.project_path = cwd;
            }
        }
        Event::Assistant {
            message_id,
            model,
            usage,
            end_turn: _,
            tool,
        } => {
            if model.starts_with('<') {
                return; // locally generated (e.g. "<synthetic>"), no API usage
            }
            if let Some(tool) = &tool {
                // Internal tools return None and leave the previous action in place.
                if let Some(action) = humanize::action(tool, agg.project_path.as_deref()) {
                    agg.last_action = Some(action.label.clone());
                    if !agg.line_sidechain {
                        agg.open_tool_at = agg.line_ts;
                        let turn = agg.turn();
                        if turn.actions.last() != Some(&action)
                            && turn.actions.len() < MAX_ACTIONS_PER_TURN
                        {
                            turn.actions.push(action);
                        }
                    }
                }
            }
            if !agg.line_sidechain {
                agg.model = Some(model.clone());
                agg.context_tokens = Some(usage.prompt_tokens());
            }
            // One response is written as one line per content block, each repeating its usage.
            if !counted.insert(message_id) {
                return;
            }
            agg.usage.add(&usage);
            agg.turn().output_tokens += usage.output;
            match (pricing.cost(&model, &usage), agg.line_ts) {
                (Some(usd), ts) => {
                    if let Some(ts) = ts {
                        agg.costs.push((ts, usd, model.clone()));
                    }
                    agg.turn().cost_usd += usd;
                    if let Some(id) = agg.line_agent.clone() {
                        *agg.subagent_costs.entry(id).or_default() += usd;
                    }
                }
                (None, _) => {
                    agg.unpriced = true;
                    agg.unpriced_models.insert(model.clone());
                }
            }
            if let Some(ts) = agg.line_ts {
                agg.output_samples.push_back((ts, usage.output));
                while agg
                    .output_samples
                    .front()
                    .is_some_and(|(t, _)| ts - *t > Duration::seconds(ACTIVITY_SECS * 2))
                {
                    agg.output_samples.pop_front();
                }
            }
        }
        Event::Title { text, user_set } => {
            let slot = if user_set {
                &mut agg.title_user
            } else {
                &mut agg.title_ai
            };
            *slot = excerpt(&text, 60);
        }
        Event::UserPrompt { text } => {
            if !agg.line_sidechain {
                let prompt = text.as_deref().and_then(|t| excerpt(t, 60));
                if agg.first_prompt.is_none() {
                    agg.first_prompt = text.as_deref().and_then(|t| excerpt(t, 50));
                }
                agg.error = None;
                agg.open_tool_at = None;
                let index = agg.turns.back().map_or(1, |t| t.index + 1);
                agg.turns.push_back(Turn {
                    index,
                    started_at: agg.line_ts,
                    ended_at: agg.line_ts,
                    prompt,
                    ..Turn::default()
                });
                if agg.turns.len() > MAX_TURNS {
                    agg.turns.pop_front();
                }
            }
        }
        Event::ToolResult { is_error } => {
            if agg.line_sidechain {
                return; // a subagent's failed tool is its own business
            }
            agg.open_tool_at = None;
            if is_error {
                let message = match &agg.last_action {
                    Some(a) => format!("Failed: {a}"),
                    None => "Tool call failed".to_owned(),
                };
                agg.set_error(message);
            } else {
                agg.error = None;
            }
        }
        Event::ApiError {
            message,
            final_attempt,
        } => {
            if final_attempt && !agg.line_sidechain {
                agg.set_error(message);
            }
        }
        Event::Compacted => agg.context_tokens = None,
        Event::TurnEnd => agg.open_tool_at = None,
        Event::ReportedCost { total_usd } => agg.reported_cost = Some(total_usd),
    }
}

fn to_session(store: &Store, id: &str, a: &Agg, now: DateTime<Utc>) -> Session {
    let pricing = &store.pricing;
    let since = a.last_activity_at.map(|t| now - t);
    let status = match since {
        Some(d) if d < RUNNING_FOR => Status::Running,
        _ if a.error.is_some() => Status::Error,
        Some(d) if d < DONE_AFTER => Status::Idle,
        _ => Status::Done,
    };
    let context_pct = match (&a.model, a.context_tokens) {
        (Some(m), Some(tokens)) => pricing
            .context_window(m)
            .map(|w| (tokens as f64 * 100.0 / w as f64).min(100.0)),
        _ => None,
    };
    let cost = a.costs.iter().fold(0.0, |sum, (_, c, _)| sum + c); // f64 sum() starts at -0.0
    Session {
        id: id.to_owned(),
        agent: store.agent,
        capabilities: store.capabilities,
        project_name: a.project_path.as_deref().map(last_segment),
        title: a
            .title_user
            .clone()
            .or_else(|| a.title_ai.clone())
            .or_else(|| a.first_prompt.clone()),
        turn_count: a.turns.back().map_or(0, |t| t.index),
        last_turn_error: a.turns.back().is_some_and(|t| t.error.is_some()),
        pending_approval: None,
        // Long-running commands look the same, hence "possibly". Only within the idle window.
        possibly_waiting: a
            .open_tool_at
            .is_some_and(|t| now - t > POSSIBLY_WAITING_AFTER && now - t < DONE_AFTER),
        project_path: a.project_path.clone(),
        model_family: a.model.as_deref().and_then(model_family),
        model: a.model.clone(),
        status,
        started_at: a.started_at,
        last_activity_at: a.last_activity_at,
        last_action: a.last_action.clone(),
        cost_usd: (!a.unpriced).then_some(cost),
        reported_cost_usd: a.reported_cost,
        context_pct,
        usage: a.usage,
        activity: activity(&a.output_samples, now),
        subagents: a.subagents.iter().cloned().collect(),
        error: a.error.clone(),
    }
}

/// Output tokens per second for each of the last 60 seconds, oldest first.
fn activity(samples: &VecDeque<(DateTime<Utc>, u64)>, now: DateTime<Utc>) -> Vec<u32> {
    let mut buckets = vec![0u32; ACTIVITY_SECS as usize];
    for (ts, tokens) in samples {
        let age = (now - *ts).num_seconds();
        if (0..ACTIVITY_SECS).contains(&age) {
            let i = (ACTIVITY_SECS - 1 - age) as usize;
            buckets[i] = buckets[i].saturating_add(u32::try_from(*tokens).unwrap_or(u32::MAX));
        }
    }
    buckets
}

/// "claude-opus-5-5" -> "Opus", "claude-3-5-sonnet-20241022" -> "Sonnet".
fn largest_first(m: BTreeMap<String, f64>) -> Vec<Slice> {
    let mut v: Vec<Slice> = m
        .into_iter()
        .map(|(name, usd)| Slice { name, usd })
        .collect();
    v.sort_by(|a, b| b.usd.total_cmp(&a.usd));
    v
}

pub fn model_family(model: &str) -> Option<String> {
    let word = model
        .strip_prefix("claude-")?
        .split('-')
        .find(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphabetic()))?;
    let mut chars = word.chars();
    let first = chars.next()?.to_ascii_uppercase();
    Some(std::iter::once(first).chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Event::*;
    use crate::parser::ToolCall;
    use chrono::FixedOffset;

    const PRICES: &str = r#"{ "models": { "claude-opus-5-5": { "input": 4, "output": 20, "cache_write_5m": 5, "cache_write_1h": 8, "cache_read": 0.2, "context_window": 1000000 } } }"#;

    fn store() -> Store {
        Store::new(Pricing::from_json(PRICES).unwrap())
    }

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn seen(ts: &str) -> Event {
        Seen {
            ts: t(ts),
            cwd: Some(r"C:\dev\api-refactor".into()),
            sidechain: false,
            agent_id: None,
        }
    }

    fn assistant(id: &str, output: u64, tool: Option<ToolCall>) -> Event {
        Assistant {
            message_id: id.into(),
            model: "claude-opus-5-5".into(),
            usage: Usage {
                input: 1000,
                output,
                ..Usage::default()
            },
            end_turn: false,
            tool,
        }
    }

    #[test]
    fn usage_counts_once_per_message_id() {
        let mut s = store();
        // one response split into thinking, text and tool_use lines, all repeating usage
        for _ in 0..3 {
            s.apply(
                "s1",
                vec![seen("2026-12-30T10:00:00Z"), assistant("m1", 500, None)],
            );
        }
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:05Z"), assistant("m2", 500, None)],
        );
        let sess = s.session("s1", t("2026-12-30T10:00:06Z")).unwrap();
        assert_eq!(sess.usage.output, 1000);
        assert_eq!(sess.usage.input, 2000);
        let expected = (2000.0 * 4.0 + 1000.0 * 20.0) / 1e6;
        assert!((sess.cost_usd.unwrap() - expected).abs() < 1e-12);
    }

    #[test]
    fn resumed_session_does_not_pay_for_copied_history() {
        let mut s = store();
        s.apply(
            "first",
            vec![seen("2026-12-30T10:00:00Z"), assistant("m1", 500, None)],
        );
        s.apply(
            "resumed",
            vec![seen("2026-12-30T11:00:00Z"), assistant("m1", 500, None)],
        );
        s.apply(
            "resumed",
            vec![seen("2026-12-30T11:00:05Z"), assistant("m2", 100, None)],
        );
        let now = t("2026-12-30T11:00:06Z");
        assert_eq!(s.session("first", now).unwrap().usage.output, 500);
        assert_eq!(s.session("resumed", now).unwrap().usage.output, 100);
    }

    #[test]
    fn turns_collect_actions_cost_and_errors_and_subagents_get_their_cost() {
        let mut s = store();
        let bash = |c: &str| ToolCall {
            name: "Bash".into(),
            command: Some(c.into()),
            file_path: None,
        };
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:00Z"), UserPrompt { text: None }],
        );
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:01Z"),
                assistant("m1", 100, Some(bash("npm test"))),
            ],
        );
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:01Z"),
                assistant("m1", 100, Some(bash("npm test"))),
            ],
        );
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:02Z"), ToolResult { is_error: true }],
        );
        s.apply(
            "s1",
            vec![
                Seen {
                    ts: t("2026-12-30T10:00:03Z"),
                    cwd: None,
                    sidechain: true,
                    agent_id: Some("a1".into()),
                },
                assistant("m2", 50, None),
            ],
        );
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:01:00Z"), UserPrompt { text: None }],
        );
        let d = s.detail("s1", t("2026-12-30T10:02:00Z")).unwrap();
        assert_eq!(d.turns.len(), 2);
        let first = &d.turns[0];
        let labels: Vec<&str> = first.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, vec!["Running npm test"]);
        assert_eq!(first.actions[0].command.as_deref(), Some("npm test"));
        assert_eq!(first.output_tokens, 150);
        assert!(first.error.is_some());
        assert_eq!(first.ended_at, Some(t("2026-12-30T10:00:03Z"))); // includes subagent time
        let sub_cost = (1000.0 * 4.0 + 50.0 * 20.0) / 1e6;
        assert!((d.subagents[0].cost_usd - sub_cost).abs() < 1e-12);
        assert!((first.cost_usd - d.session.cost_usd.unwrap()).abs() < 1e-12);
        assert_eq!(d.turns[1].index, 2);
    }

    #[test]
    fn title_prefers_user_then_agent_then_first_prompt() {
        let mut s = store();
        let prompt = |text: &str| UserPrompt {
            text: Some(text.into()),
        };
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:00Z"),
                prompt(
                    "Please migrate the auth flow to the new token service and keep the old one",
                ),
            ],
        );
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:01:00Z"), prompt("second prompt")],
        );
        let now = t("2026-12-30T10:02:00Z");
        let title = s.session("s1", now).unwrap().title.unwrap();
        assert_eq!(title, "Please migrate the auth flow to the new token…");
        s.apply(
            "s1",
            vec![Title {
                text: "Auth migration".into(),
                user_set: false,
            }],
        );
        assert_eq!(
            s.session("s1", now).unwrap().title.as_deref(),
            Some("Auth migration")
        );
        s.apply(
            "s1",
            vec![Title {
                text: "My name".into(),
                user_set: true,
            }],
        );
        s.apply(
            "s1",
            vec![Title {
                text: "Later AI title".into(),
                user_set: false,
            }],
        );
        assert_eq!(
            s.session("s1", now).unwrap().title.as_deref(),
            Some("My name")
        );
        let d = s.detail("s1", now).unwrap();
        assert_eq!(d.turns[1].prompt.as_deref(), Some("second prompt"));
        assert_eq!(d.session.turn_count, 2);
    }

    #[test]
    fn internal_tools_keep_the_previous_action_and_last_turn_error_is_reported() {
        let mut s = store();
        let call = |name: &str| ToolCall {
            name: name.into(),
            command: Some("npm test".into()),
            file_path: None,
        };
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:00Z"), UserPrompt { text: None }],
        );
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:01Z"),
                assistant("m1", 10, Some(call("Bash"))),
            ],
        );
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:02Z"), ToolResult { is_error: true }],
        );
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:03Z"),
                assistant("m2", 10, Some(call("wrap_up"))),
            ],
        );
        let sess = s.session("s1", t("2026-12-30T11:00:00Z")).unwrap();
        assert_eq!(sess.last_action.as_deref(), Some("Running npm test"));
        assert!(sess.last_turn_error);
        assert_eq!(sess.turn_count, 1);
        assert_eq!(
            s.detail("s1", t("2026-12-30T11:00:00Z")).unwrap().turns[0]
                .actions
                .len(),
            1
        );
    }

    #[test]
    fn sessions_carry_their_agent_and_its_capabilities() {
        let mut s = store();
        let now = t("2026-12-30T10:00:10Z");
        s.apply("s1", vec![seen("2026-12-30T10:00:00Z")]);
        let before = s.session("s1", now).unwrap();
        assert_eq!(
            (before.agent, before.capabilities),
            ("unknown", Capabilities::MONITOR_ONLY)
        );
        let caps = Capabilities {
            cost: true,
            ..Capabilities::MONITOR_ONLY
        };
        s.set_agent("claude-code", caps);
        let after = s.snapshot(
            now.with_timezone(&FixedOffset::east_opt(0).unwrap()),
            Duration::days(7),
        );
        assert_eq!(after.sessions[0].agent, "claude-code");
        assert_eq!(after.sessions[0].capabilities, caps);
    }

    #[test]
    fn an_unanswered_tool_call_is_possibly_waiting_until_its_result() {
        let mut s = store();
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:00Z"),
                Event::Assistant {
                    message_id: "m1".into(),
                    model: "claude-opus-5-6".into(),
                    usage: Usage::default(),
                    end_turn: false,
                    tool: Some(ToolCall {
                        name: "Bash".into(),
                        command: Some("git push".into()),
                        file_path: None,
                    }),
                },
            ],
        );
        let at = |s: &Store, ts: &str| s.session("s1", t(ts)).unwrap().possibly_waiting;
        assert!(!at(&s, "2026-12-30T10:00:05Z"), "not before 6 s");
        assert!(at(&s, "2026-12-30T10:00:07Z"));
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:08Z"), ToolResult { is_error: false }],
        );
        assert!(!at(&s, "2026-12-30T10:00:20Z"), "cleared by the result");
    }

    #[test]
    fn status_follows_activity_and_errors() {
        let mut s = store();
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:00Z"), assistant("m1", 10, None)],
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:00:10Z")).unwrap().status,
            Status::Running
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:00:45Z")).unwrap().status,
            Status::Idle
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:31:00Z")).unwrap().status,
            Status::Done
        );

        s.apply(
            "s1",
            vec![seen("2026-12-30T10:01:00Z"), ToolResult { is_error: true }],
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:01:10Z")).unwrap().status,
            Status::Running
        );
        let errored = s.session("s1", t("2026-12-30T10:02:00Z")).unwrap();
        assert_eq!(errored.status, Status::Error);
        assert!(errored.error.is_some());

        s.apply(
            "s1",
            vec![seen("2026-12-30T10:03:00Z"), UserPrompt { text: None }],
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:04:00Z")).unwrap().status,
            Status::Idle
        );
    }

    #[test]
    fn retries_and_subagent_failures_do_not_mark_error() {
        let mut s = store();
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:00Z"),
                ApiError {
                    message: "overloaded".into(),
                    final_attempt: false,
                },
            ],
        );
        s.apply(
            "s1",
            vec![
                Seen {
                    ts: t("2026-12-30T10:00:01Z"),
                    cwd: None,
                    sidechain: true,
                    agent_id: Some("a1".into()),
                },
                ToolResult { is_error: true },
            ],
        );
        let sess = s.session("s1", t("2026-12-30T10:05:00Z")).unwrap();
        assert_eq!(sess.status, Status::Idle);
        assert_eq!(sess.subagents, vec!["a1".to_string()]);
    }

    #[test]
    fn subagent_usage_adds_cost_but_not_context_or_model() {
        let mut s = store();
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:00Z"), assistant("m1", 0, None)],
        );
        s.apply(
            "s1",
            vec![
                Seen {
                    ts: t("2026-12-30T10:00:01Z"),
                    cwd: None,
                    sidechain: true,
                    agent_id: Some("a1".into()),
                },
                Assistant {
                    message_id: "m2".into(),
                    model: "claude-opus-5-5".into(),
                    usage: Usage {
                        input: 900_000,
                        ..Usage::default()
                    },
                    end_turn: false,
                    tool: None,
                },
            ],
        );
        let sess = s.session("s1", t("2026-12-30T10:00:02Z")).unwrap();
        assert_eq!(sess.usage.input, 901_000);
        assert!((sess.context_pct.unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(sess.project_name.as_deref(), Some("api-refactor"));
        assert_eq!(sess.model_family.as_deref(), Some("Opus"));
    }

    #[test]
    fn unknown_model_makes_cost_unknown_and_synthetic_is_ignored() {
        let mut s = store();
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:00Z"),
                Assistant {
                    message_id: "x".into(),
                    model: "<synthetic>".into(),
                    usage: Usage::default(),
                    end_turn: false,
                    tool: None,
                },
            ],
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:00:01Z")).unwrap().cost_usd,
            Some(0.0)
        );
        s.apply(
            "s1",
            vec![
                seen("2026-12-30T10:00:02Z"),
                Assistant {
                    message_id: "y".into(),
                    model: "claude-new-9".into(),
                    usage: Usage {
                        output: 5,
                        ..Usage::default()
                    },
                    end_turn: false,
                    tool: None,
                },
            ],
        );
        assert_eq!(
            s.session("s1", t("2026-12-30T10:00:03Z")).unwrap().cost_usd,
            None
        );
    }

    #[test]
    fn snapshot_sorts_by_attention_and_buckets_spend_by_local_day() {
        let mut s = store();
        // IST is UTC+5:30. 2026-12-28 is a Monday.
        s.apply(
            "old",
            vec![seen("2026-11-30T10:00:00Z"), assistant("o", 50_000, None)],
        ); // last month
        s.apply(
            "mon",
            vec![seen("2026-12-27T19:00:00Z"), assistant("w", 50_000, None)],
        ); // Mon 00:30 IST
        s.apply(
            "err",
            vec![
                seen("2026-12-30T09:00:00Z"),
                assistant("e", 50_000, None),
                ToolResult { is_error: true },
            ],
        );
        s.apply(
            "run",
            vec![seen("2026-12-30T09:59:50Z"), assistant("r", 50_000, None)],
        );
        let ist = FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        let now = t("2026-12-30T10:00:00Z").with_timezone(&ist);
        let snap = s.snapshot(now, Duration::days(7));
        let ids: Vec<_> = snap.sessions.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["err", "run", "mon"]);
        let one = (1000.0 * 4.0 + 50_000.0 * 20.0) / 1e6;
        assert!((snap.totals.today_usd - 2.0 * one).abs() < 1e-9);
        assert!((snap.totals.week_usd - 3.0 * one).abs() < 1e-9);
        assert!((snap.totals.month_usd - 3.0 * one).abs() < 1e-9);
        assert_eq!((snap.totals.running, snap.totals.errors), (1, 1));
        let m = &snap.costs.month.by_model;
        assert_eq!((m.len(), m[0].name.as_str()), (1, "Opus"));
        assert!((m[0].usd - 3.0 * one).abs() < 1e-9);
        let p = &snap.costs.today.by_project;
        assert!((p[0].usd - 2.0 * one).abs() < 1e-9);
        assert!(snap.costs.unpriced_models.is_empty());
        let d = &snap.costs.daily;
        assert_eq!(d.len(), 30, "Dec 1 to Dec 30 in IST");
        assert_eq!(d.last().unwrap().date, "2026-12-30");
        assert!((d.last().unwrap().usd - 2.0 * one).abs() < 1e-9);
        assert!((d.iter().map(|x| x.usd).sum::<f64>() - 3.0 * one).abs() < 1e-9);

        s.apply(
            "new",
            vec![
                seen("2026-12-30T09:59:55Z"),
                Assistant {
                    message_id: "n".into(),
                    model: "claude-new-9".into(),
                    usage: Usage::default(),
                    end_turn: false,
                    tool: None,
                },
            ],
        );
        let snap = s.snapshot(now, Duration::days(7));
        assert!(snap.totals.incomplete);
        assert_eq!(snap.costs.unpriced_models, vec!["claude-new-9".to_owned()]);
    }

    #[test]
    fn activity_line_buckets_last_minute() {
        let mut s = store();
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:00Z"), assistant("m1", 120, None)],
        );
        s.apply(
            "s1",
            vec![seen("2026-12-30T10:00:59Z"), assistant("m2", 30, None)],
        );
        let a = s.session("s1", t("2026-12-30T10:01:00Z")).unwrap().activity;
        assert_eq!(a.len(), 60);
        assert_eq!(a[58], 30); // 1 s old; a[59] is the current second
        assert_eq!(a[0], 0); // 60 s old, outside the window
        assert_eq!(a.iter().sum::<u32>(), 30);
    }

    #[test]
    fn helpers() {
        assert_eq!(model_family("claude-opus-5-5").as_deref(), Some("Opus"));
        assert_eq!(
            model_family("claude-3-5-sonnet-20241022").as_deref(),
            Some("Sonnet")
        );
        assert_eq!(model_family("<synthetic>"), None);
    }
}
