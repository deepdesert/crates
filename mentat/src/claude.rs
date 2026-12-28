//! How Claude Code answers. `auth status` says who is signed in, as JSON. How
//! much of the plan is used it says in words, in answer to its own `/usage`:
//!
//! ```text
//! Current session: 12% used · resets 3:59pm (America/New_York)
//! Current week (all models): 52% used · day 6 of 7 · resets Dec 28 at 1pm (America/New_York)
//! ```

use super::chat::{Said, Setup, Step, Tools};
use super::usage::{Limit, Usage};
use super::{Login, Look, Model, PATIENCE, Tool, USAGE_PATIENCE, capital};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::process::Stdio;
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time};
use time_tz::{Offset, PrimitiveDateTimeExt, TimeZone, timezones};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

pub(super) async fn look(tool: &Tool) -> Option<Look> {
    let login = login(tool).await?;
    let usage = if login.signed_in {
        usage(tool).await
    } else {
        None
    };
    Some(Look { login, usage })
}

/// A conversation with the program: a question on each line that goes in, and
/// what it does on each line that comes out.
pub(super) struct Talk {
    _child: Child,
    words: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    /// Whether the answer under way has words in it.
    spoke: bool,
    /// Whether it was asked to stop.
    stopped: bool,
    /// The app's own tools, when it gave any.
    tools: Option<Tools>,
    /// The uses of those tools, when what they answer is wanted.
    own: Option<BTreeSet<String>>,
    /// What the one who asks is called.
    person: String,
}

impl Talk {
    /// Starts the program with the web and the app's tools, and with nothing
    /// else: no shell, no files, and nothing of the user's own setup.
    pub(super) fn start(tool: &Tool, setup: &Setup) -> Option<Self> {
        tool.prepare().ok()?;
        let own = setup.tools.as_ref().map(|tools| {
            let server = json!({
                "command": tools.program,
                "args": tools.words,
                "env": tools.environment,
            });
            json!({"mcpServers": {&tools.name: server}}).to_string()
        });
        let mut allowed = "WebSearch,WebFetch".to_string();
        if let Some(tools) = &setup.tools {
            allowed.push_str(&format!(",mcp__{}", tools.name));
        }
        let mut words = vec![
            "-p",
            "--setting-sources",
            "",
            // Only the tools that are named here, and none of the user's.
            "--strict-mcp-config",
            "--tools",
            "WebSearch,WebFetch",
            "--allowedTools",
            &allowed,
            "--permission-mode",
            "dontAsk",
            "--permission-prompts",
            "none",
            "--disable-slash-commands",
            "--system-prompt",
            &setup.briefing,
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--include-partial-messages",
            "--verbose",
            "--no-session-persistence",
        ];
        if let Some(own) = &own {
            words.extend(["--mcp-config", own]);
        }
        if let Some(model) = &setup.model {
            words.extend(["--model", model]);
        }
        if let Some(effort) = &setup.effort {
            words.extend(["--effort", effort]);
        }
        let form = setup.form.as_ref().map(Value::to_string);
        if let Some(form) = &form {
            words.extend(["--json-schema", form]);
        }
        let mut child = tool.command(&words).stdin(Stdio::piped()).spawn().ok()?;
        let (words, out) = (child.stdin.take()?, child.stdout.take()?);
        Some(Self {
            _child: child,
            words,
            lines: BufReader::new(out).lines(),
            spoke: false,
            stopped: false,
            tools: setup.tools.clone(),
            own: setup.form.is_some().then(BTreeSet::new),
            person: setup.person.clone(),
        })
    }

    async fn say(&mut self, words: &Value) -> Option<()> {
        let line = format!("{words}\n");
        self.words.write_all(line.as_bytes()).await.ok()?;
        self.words.flush().await.ok()
    }

    pub(super) async fn ask(&mut self, question: &str) -> Option<()> {
        self.spoke = false;
        self.stopped = false;
        // Words that start with a slash would be a command of the program's.
        let question = if question.trim_start().starts_with('/') {
            format!("The {} writes: {question}", self.person)
        } else {
            question.to_string()
        };
        let message = json!({"role": "user", "content": question});
        self.say(&json!({"type": "user", "message": message})).await
    }

    pub(super) async fn stop(&mut self) -> Option<()> {
        self.stopped = true;
        let request = json!({"subtype": "interrupt"});
        self.say(&json!({"type": "control_request", "request_id": "stop", "request": request}))
            .await
    }

    /// The next line. `None` when the program has ended.
    pub(super) async fn hear(&mut self) -> Option<String> {
        self.lines.next_line().await.ok()?
    }

    /// What a line means for the conversation.
    pub(super) fn take(&mut self, line: &str) -> Vec<Said> {
        let Ok(heard) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        // What a helper of the program does is not the answer.
        if heard["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        match heard["type"].as_str() {
            Some("stream_event") => {
                let event = &heard["event"];
                let begins = event["type"] == "content_block_start"
                    && event["content_block"]["type"] == "text";
                if begins && self.spoke {
                    return vec![Said::Words("\n\n".to_string())];
                }
                match event["delta"]["text"].as_str() {
                    Some(words) if event["delta"]["type"] == "text_delta" => {
                        self.spoke = true;
                        vec![Said::Words(words.to_string())]
                    }
                    _ => Vec::new(),
                }
            }
            Some("assistant") => {
                let parts = heard["message"]["content"].as_array();
                let used = || {
                    parts
                        .into_iter()
                        .flatten()
                        .filter(|p| p["type"] == "tool_use")
                };
                if let (Some(own), Some(tools)) = (&mut self.own, &self.tools) {
                    let server = format!("mcp__{}__", tools.name);
                    let ours =
                        |p: &&Value| p["name"].as_str().is_some_and(|n| n.starts_with(&server));
                    own.extend(
                        used()
                            .filter(ours)
                            .filter_map(|p| Some(p["id"].as_str()?.to_string())),
                    );
                }
                used()
                    .filter_map(|part| {
                        step(self.tools.as_ref(), part["name"].as_str()?, &part["input"])
                    })
                    .map(Said::Step)
                    .collect()
            }
            Some("user") => {
                let Some(own) = &self.own else {
                    return Vec::new();
                };
                let parts = heard["message"]["content"].as_array();
                let answers = parts.into_iter().flatten().filter(|part| {
                    let of = part["tool_use_id"].as_str();
                    part["type"] == "tool_result" && of.is_some_and(|id| own.contains(id))
                });
                answers.flat_map(|part| told(&part["content"])).collect()
            }
            Some("result") => {
                let words = heard["result"].as_str().unwrap_or_default().trim();
                let form = &heard["structured_output"];
                if form.is_object() && !self.stopped {
                    return vec![Said::Form(form.to_string()), Said::Done];
                }
                vec![if self.stopped {
                    Said::Stopped
                } else if heard["is_error"] == true {
                    let why = Some(words).filter(|w| !w.is_empty());
                    Said::Failed(
                        why.unwrap_or("The answer could not be finished.")
                            .to_string(),
                    )
                } else if !self.spoke && !words.is_empty() {
                    // An answer that did not come in pieces.
                    return vec![Said::Words(words.to_string()), Said::Done];
                } else {
                    Said::Done
                }]
            }
            _ => Vec::new(),
        }
    }
}

/// The models of the login. The program says them when it is greeted.
pub(super) async fn models(tool: &Tool) -> Option<Vec<Model>> {
    let asked = async {
        tool.prepare().ok()?;
        let words = [
            "-p",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--tools",
            "",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
        ];
        let mut child = tool.command(&words).stdin(Stdio::piped()).spawn().ok()?;
        let (mut words, out) = (child.stdin.take()?, child.stdout.take()?);
        let greeting = json!({"type": "control_request", "request_id": "greet",
            "request": {"subtype": "initialize"}});
        words
            .write_all(format!("{greeting}\n").as_bytes())
            .await
            .ok()?;
        words.flush().await.ok()?;
        let mut lines = BufReader::new(out).lines();
        while let Some(line) = lines.next_line().await.ok()? {
            let heard: Value = serde_json::from_str(&line).unwrap_or_default();
            if heard["type"] == "control_response" {
                return Some(models_in(&heard["response"]["response"]["models"]));
            }
        }
        None
    };
    let models = tokio::time::timeout(PATIENCE, asked).await.ok()??;
    (!models.is_empty()).then_some(models)
}

/// The models in what the program says. It lists the usual one twice: by its
/// own name, and first of all as the default.
fn models_in(said: &Value) -> Vec<Model> {
    const DEFAULT: &str = "default";
    let list = said.as_array().map_or(&[][..], Vec::as_slice);
    let text = |of: &Value, name: &str| of[name].as_str().unwrap_or_default().to_string();
    let default = list.iter().find(|m| m["value"] == DEFAULT);
    let usual = default.map(|m| text(m, "resolvedModel"));
    list.iter()
        .filter(|m| m["value"].is_string() && m["value"] != DEFAULT)
        .map(|m| Model {
            id: text(m, "value"),
            name: text(m, "displayName"),
            about: text(m, "description"),
            efforts: m["supportedEffortLevels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|effort| effort.as_str().map(str::to_string))
                .collect(),
            usual: usual.as_ref().is_some_and(|id| *id == m["resolvedModel"]),
            earlier: m["overflow"] == true,
        })
        .collect()
}

/// What a tool answered: a text, or a list of them.
pub(super) fn told(content: &Value) -> Vec<Said> {
    let texts: Vec<&str> = match content {
        Value::String(text) => vec![text],
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
        _ => Vec::new(),
    };
    texts
        .into_iter()
        .map(|t| Said::Told(t.to_string()))
        .collect()
}

/// One thing the program looks up.
fn step(tools: Option<&Tools>, name: &str, with: &Value) -> Option<Step> {
    match name {
        "WebSearch" => Some(Step::Searched(with["query"].as_str()?.to_string())),
        "WebFetch" => Some(Step::Read(with["url"].as_str()?.to_string())),
        _ => {
            let tools = tools?;
            let own = name.strip_prefix("mcp__")?.strip_prefix(&*tools.name)?;
            Some(Step::asked(tools, own.strip_prefix("__")?, with))
        }
    }
}

/// Who is signed in. Signed out, the program answers with an exit code of 1.
pub(super) async fn login(tool: &Tool) -> Option<Login> {
    let words = ["auth", "status", "--json"];
    login_in(&tool.run(&words, PATIENCE).await?.0)
}

async fn usage(tool: &Tool) -> Option<Usage> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        result: String,
    }
    // No tools, no project and nothing of the user's own setup.
    let words = [
        "-p",
        "/usage",
        "--output-format",
        "json",
        "--no-session-persistence",
        "--safe-mode",
        "--strict-mcp-config",
        "--tools",
        "",
    ];
    let (said, _) = tool.run(&words, USAGE_PATIENCE).await?;
    let answer: Answer = serde_json::from_str(&said).ok()?;
    Some(limits_in(&answer.result, OffsetDateTime::now_utc()))
}

/// What the program says about a login. It says more, and that is not kept.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    #[serde(default)]
    logged_in: bool,
    email: Option<String>,
    org_name: Option<String>,
    org_id: Option<String>,
    plan_tier: Option<String>,
    subscription_type: Option<String>,
}

/// The name of a plan. Anthropic renamed "Max 5x" to Max and "Max 20x" to
/// Ultra, and the program still writes the old names.
fn plan_name(tier: Option<&str>, kind: Option<&str>) -> Option<String> {
    match tier {
        Some("max_5x") => Some("Max".to_string()),
        Some("max_20x") => Some("Ultra".to_string()),
        _ => capital(kind?),
    }
}

fn login_in(said: &str) -> Option<Login> {
    let said: Status = serde_json::from_str(said).ok()?;
    let filled = |text: Option<String>| text.filter(|t| !t.trim().is_empty());
    Some(Login {
        signed_in: said.logged_in,
        plan: plan_name(said.plan_tier.as_deref(), said.subscription_type.as_deref()),
        email: filled(said.email),
        organization: filled(said.org_name),
        organization_id: filled(said.org_id),
    })
}

/// Reads the limits out of the program's words. A line in another form is
/// passed over.
fn limits_in(words: &str, now: OffsetDateTime) -> Usage {
    let limits = words
        .lines()
        .filter_map(|line| {
            let (about, said) = line.trim().strip_prefix("Current ")?.split_once(':')?;
            let mut parts = said.split('\u{B7}').map(str::trim);
            let used: f64 = parts.next()?.strip_suffix("% used")?.trim().parse().ok()?;
            let resets = parts.find_map(|part| part.strip_prefix("resets "));
            let (name, one_model) = name_of(about.trim())?;
            Some(Limit {
                name,
                used: used.clamp(0.0, 100.0),
                resets: resets.map(|r| r.split(" (").next().unwrap_or(r).to_string()),
                resets_at: resets.and_then(|r| moment(r, now)),
                one_model,
            })
        })
        .collect();
    Usage { limits }
}

/// The short name of a limit, and whether it is on one model.
fn name_of(about: &str) -> Option<(String, bool)> {
    if about == "session" {
        return Some(("Session".to_string(), false));
    }
    let scope = about.strip_prefix("week")?.trim();
    let scope = scope.strip_prefix('(').and_then(|s| s.strip_suffix(')'));
    Some(match scope {
        None | Some("all models") => ("Weekly".to_string(), false),
        Some(model) => (
            model.strip_suffix(" only").unwrap_or(model).to_string(),
            true,
        ),
    })
}

/// The moment that `Dec 28 at 1pm (America/New_York)` or `3:59pm (…)` stands
/// for, as the next one after `now`. `None` for words in another form, and for
/// a time that does not say on whose clock.
fn moment(words: &str, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let (words, zone) = words.split_once(" (")?;
    let tz = timezones::get_by_name(zone.strip_suffix(')')?)?;
    let today = now.to_offset(tz.get_offset_utc(&now).to_utc()).date();
    // An hour that comes twice, in autumn, is taken the first time.
    let at = |date: Date, time: Time| {
        PrimitiveDateTime::new(date, time)
            .assume_timezone(tz)
            .map_or_else(time_tz::OffsetError::take_first, Some)
    };
    // A moment just gone is still the one meant.
    let slack = Duration::hours(1);
    match words.split_once(" at ") {
        Some((day, time)) => {
            let (month, day) = day.split(',').next()?.trim().split_once(' ')?;
            let (month, day) = (month_of(month)?, day.trim().parse().ok()?);
            let time = time_of(time)?;
            [today.year(), today.year() + 1]
                .into_iter()
                .filter_map(|year| at(Date::from_calendar_date(year, month, day).ok()?, time))
                .find(|moment| *moment + slack >= now)
        }
        None => {
            let time = time_of(words)?;
            [today, today.next_day()?]
                .into_iter()
                .filter_map(|date| at(date, time))
                .find(|moment| *moment + slack >= now)
        }
    }
}

fn month_of(name: &str) -> Option<Month> {
    const NAMES: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let short = name.get(..3)?.to_lowercase();
    let at = NAMES.iter().position(|n| *n == short)?;
    Month::try_from(at as u8 + 1).ok()
}

/// A time such as `1pm` or `11:59am`.
fn time_of(words: &str) -> Option<Time> {
    let words = words.trim().to_lowercase();
    let (clock, afternoon) = match words.strip_suffix("pm") {
        Some(clock) => (clock, true),
        None => (words.strip_suffix("am")?, false),
    };
    let (hour, minute) = clock.trim().split_once(':').unwrap_or((clock.trim(), "0"));
    let hour: u8 = hour.parse().ok().filter(|h| (1..=12).contains(h))?;
    Time::from_hms(
        hour % 12 + if afternoon { 12 } else { 0 },
        minute.parse().ok()?,
        0,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn a_step_says_what_is_looked_up() {
        let tools = Tools {
            name: "stocks".to_string(),
            first: vec!["symbol".to_string()],
            ..Tools::default()
        };
        let web = |name: &str, with: Value| step(Some(&tools), name, &with);
        assert_eq!(
            web("WebSearch", json!({"query": "PEP results"})),
            Some(Step::Searched("PEP results".to_string()))
        );
        assert_eq!(
            web("WebFetch", json!({"url": "https://example.com/a"})),
            Some(Step::Read("https://example.com/a".to_string()))
        );
        assert_eq!(
            web(
                "mcp__stocks__history",
                json!({"symbol": "SPY", "range": "1y"})
            ),
            Some(Step::Asked {
                name: "history".to_string(),
                about: "SPY, 1y".to_string()
            })
        );
        assert_eq!(web("Bash", json!({"command": "ls"})), None);
        // Another server's tools are not the app's, and an app can have none.
        assert_eq!(web("mcp__other__history", json!({})), None);
        assert_eq!(step(None, "mcp__stocks__history", &json!({})), None);
    }

    #[test]
    fn the_models_are_read_with_their_efforts() {
        let said = json!([
            {"value": "default", "resolvedModel": "m-2", "displayName": "Default"},
            {"value": "big", "resolvedModel": "m-2", "displayName": "Big 2",
             "description": "For hard work", "supportedEffortLevels": ["low", "high"]},
            {"value": "small", "resolvedModel": "s-1", "displayName": "Small 1"},
            {"value": "m-1", "resolvedModel": "m-1", "displayName": "Big 1", "overflow": true},
            {"displayName": "without a value"}
        ]);
        let models = models_in(&said);
        let brief: Vec<_> = models
            .iter()
            .map(|m| (m.id.as_str(), m.efforts.len(), m.usual, m.earlier))
            .collect();
        assert_eq!(
            brief,
            [
                ("big", 2, true, false),
                ("small", 0, false, false),
                ("m-1", 0, false, true)
            ]
        );
        assert_eq!(models[0].about, "For hard work");
        assert!(models_in(&Value::Null).is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_program_is_greeted_for_its_models_and_not_asked_anything() {
        use super::super::tests::made_up;
        use crate::{App, Provider};
        let root = tempfile::tempdir().unwrap();
        let app = App::new("made-up", "Made Up", "1.0.0", root.path().join("app"));
        let script = r#"read -r line; printf '%s\n' "$line" > "$(dirname "$0")/heard"
echo '{"type":"system"}'
echo '{"type":"control_response","response":{"subtype":"success","request_id":"greet","response":{"models":[{"value":"big","displayName":"Big 2"}]}}}'
cat > /dev/null"#;
        let file = made_up(root.path(), Provider::Claude, script);
        let claude = Tool::new(Provider::Claude, file, &app, None);
        assert_eq!(claude.models().await.unwrap()[0].name, "Big 2");
        let heard = std::fs::read_to_string(root.path().join("heard")).unwrap();
        assert!(heard.contains("initialize") && !heard.contains(r#""type":"user""#));
        // One that ends without a word has none.
        let file = made_up(root.path(), Provider::Claude, "exit 0");
        let gone = Tool::new(Provider::Claude, file, &app, None);
        assert_eq!(gone.models().await, None);
    }

    #[test]
    fn plans_go_by_the_names_they_are_sold_under() {
        let name = |tier, kind| plan_name(tier, kind);
        assert_eq!(name(Some("max_20x"), Some("max")).as_deref(), Some("Ultra"));
        assert_eq!(name(Some("max_5x"), Some("max")).as_deref(), Some("Max"));
        assert_eq!(name(None, Some("max")).as_deref(), Some("Max"));
        assert_eq!(name(Some("new"), Some("pro")).as_deref(), Some("Pro"));
        assert_eq!(name(None, None), None);
        assert_eq!(name(None, Some("")), None);
    }

    #[test]
    fn a_login_is_read_from_what_the_program_says() {
        let login = login_in(
            r#"{"loggedIn":true,"authMethod":"claude.ai","email":"a@example.com","orgId":"o1",
                "orgName":"Example","subscriptionType":"max","planTier":"max_20x",
                "somethingNew":{"x":1},"loginExpiresAt":null}"#,
        )
        .unwrap();
        assert!(login.signed_in);
        assert_eq!(login.email.as_deref(), Some("a@example.com"));
        assert_eq!(login.plan.as_deref(), Some("Ultra"));
        let out = login_in(r#"{"loggedIn":false,"email":"","configDirectory":"/x"}"#).unwrap();
        assert_eq!(out, Login::default());
        assert_eq!(login_in("not json"), None);
    }

    /// What Claude Code 2.1.358 answers, with other numbers.
    const SAID: &str = "You are currently using your subscription to power your Claude Code usage\n\n\
        Current session: 12% used \u{B7} resets 3:59pm (America/New_York)\n\
        Current week (all models): 52% used \u{B7} day 6 of 7 \u{B7} resets Dec 28 at 1pm (America/New_York)\n\
        Current week (Fable): 100% used \u{B7} resets Dec 28 at 1pm (America/New_York)\n\
        Current week (Sonnet only): 3.5% used\n\n\
        What's contributing to your usage?\nLast 24h \u{B7} 10 requests\n  100%  Current habits: long ones\n";

    #[test]
    fn the_limits_are_read_out_of_the_programs_words() {
        let now = datetime!(2026-12-26 22:00 UTC);
        let usage = limits_in(SAID, now);
        let names: Vec<_> = usage.limits.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Session", "Weekly", "Fable", "Sonnet"]);
        assert_eq!(usage.limits[1].used, 52.0);
        assert_eq!(usage.limits[1].resets.as_deref(), Some("Dec 28 at 1pm"));
        assert_eq!(
            usage.limits[1].resets_at,
            Some(datetime!(2026-12-28 18:00 UTC))
        );
        assert_eq!(usage.limits[3].used, 3.5);
        assert_eq!(usage.limits[3].resets, None);
        // One model at its end does not stop the others.
        assert_eq!(usage.tightest().unwrap().name, "Weekly");
    }

    #[test]
    fn a_login_with_no_limits_gives_none() {
        let signed_out = "Estimated cost:        $0.0000\nTotal duration (API):  0s\n";
        for words in [signed_out, "", "Current week (all models): soon", "Current"] {
            let usage = limits_in(words, OffsetDateTime::UNIX_EPOCH);
            assert_eq!(usage, Usage::default(), "{words}");
            assert!(usage.tightest().is_none());
        }
    }

    #[test]
    fn a_reset_is_the_next_moment_of_that_name() {
        let now = datetime!(2026-12-26 22:00 UTC);
        let at = |words| moment(words, now);
        // 3:59 PM has gone in New York, so it is tomorrow's.
        assert_eq!(
            at("3:59pm (America/New_York)"),
            Some(datetime!(2026-12-27 20:59 UTC))
        );
        assert_eq!(
            at("9pm (America/New_York)"),
            Some(datetime!(2026-12-27 2:00 UTC))
        );
        assert_eq!(
            at("12am (Europe/London)"),
            Some(datetime!(2026-12-27 0:00 UTC))
        );
        // A day in January is next year's.
        assert_eq!(
            at("Jan 2 at 12pm (America/New_York)"),
            Some(datetime!(2027-01-02 17:00 UTC))
        );
        for odd in [
            "soon",
            "Dec 28",
            "1pm",
            "13pm (America/New_York)",
            "1pm (Nowhere)",
        ] {
            assert_eq!(at(odd), None, "{odd}");
        }
    }

    /// Claude Code as a script that does this.
    #[cfg(unix)]
    fn made_up_claude(root: &std::path::Path, script: &str) -> Tool {
        use super::super::tests::made_up;
        use crate::{App, Provider};
        let app = App::new("made-up", "Made Up", "1.0.0", root.join("app"));
        let file = made_up(root, Provider::Claude, script);
        Tool::new(Provider::Claude, file, &app, None)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_login_is_asked_for_its_quota_only_when_somebody_is_signed_in() {
        let root = tempfile::tempdir().unwrap();
        let script = |signed_in: bool| {
            format!(
                r#"case "$*" in
  "auth status --json") echo '{{"loggedIn":{signed_in},"email":"a@example.com","subscriptionType":"pro"}}' ;;
  *) echo asked >> "$(dirname "$0")/asked"
     echo '{{"result":"Current session: 12% used \u00b7 resets 3:59pm (America/New_York)"}}' ;;
esac"#
            )
        };
        let asked = root.path().join("asked");
        let out = made_up_claude(root.path(), &script(false))
            .look()
            .await
            .unwrap();
        assert!(!out.login.signed_in && out.usage.is_none() && !asked.exists());
        let look = made_up_claude(root.path(), &script(true))
            .look()
            .await
            .unwrap();
        assert_eq!(look.login.plan.as_deref(), Some("Pro"));
        let limits = look.usage.unwrap().limits;
        assert_eq!((limits.len(), limits[0].used), (1, 12.0));
        assert!(asked.exists());
    }

    /// A conversation with a program that only listens.
    #[cfg(unix)]
    async fn talk(root: &std::path::Path, form: bool) -> Talk {
        let tool = made_up_claude(root, "cat > /dev/null");
        let setup = Setup {
            tools: Some(Tools {
                name: "stocks".to_string(),
                ..Tools::default()
            }),
            form: form.then(|| json!({"type": "object"})),
            model: Some("big".to_string()),
            effort: Some("high".to_string()),
            ..Setup::default()
        };
        tool.prepare().unwrap();
        Talk::start(&tool, &setup).unwrap()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_answer_in_a_form_comes_with_what_the_apps_tools_said() {
        let root = tempfile::tempdir().unwrap();
        let mut talk = talk(root.path(), true).await;
        let used = |name: &str, id: &str| {
            json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": id, "name": name, "input": {}}]}})
        };
        let said = |id: &str, content: Value| {
            json!({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": id, "content": content}]}})
        };
        let mut take = |line: Value| talk.take(&line.to_string());
        assert_eq!(take(used("mcp__stocks__quote", "1")).len(), 1);
        assert!(take(used("Bash", "2")).is_empty());
        // The app's own answers are handed on, as one text or as several.
        let told = |text: &str| Said::Told(text.to_string());
        assert_eq!(take(said("1", json!("SPY is up"))), [told("SPY is up")]);
        let parts = json!([{"text": "one"}, {"image": 1}, {"text": "two"}]);
        assert_eq!(take(said("1", parts)), [told("one"), told("two")]);
        assert!(take(said("1", json!(5))).is_empty());
        // Those of another tool are not.
        assert!(take(said("2", json!("a file"))).is_empty());
        let form = json!({"insights": []});
        let done = json!({"type": "result", "result": "", "structured_output": form});
        assert_eq!(take(done), [Said::Form(form.to_string()), Said::Done]);
        for nothing in [json!({"type": "other"}), json!(null)] {
            assert!(take(nothing).is_empty());
        }
        assert!(talk.take("not json").is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_answer_ends_as_the_program_says() {
        let root = tempfile::tempdir().unwrap();
        let mut talk = talk(root.path(), false).await;
        let result = |words: &str, wrong: bool| {
            json!({"type": "result", "result": words, "is_error": wrong}).to_string()
        };
        // One that did not come in pieces is given whole.
        let whole = [Said::Words("It rose.".to_string()), Said::Done];
        assert_eq!(talk.take(&result(" It rose. ", false)), whole);
        assert_eq!(talk.take(&result("", false)), [Said::Done]);
        let failed = |why: &str| [Said::Failed(why.to_string())];
        assert_eq!(
            talk.take(&result("Limit reached", true)),
            failed("Limit reached")
        );
        let unknown = failed("The answer could not be finished.");
        assert_eq!(talk.take(&result("", true)), unknown);
        // Without a form nobody asked for what a tool said.
        let user = json!({"type": "user", "message": {"content": []}}).to_string();
        assert!(talk.take(&user).is_empty());
        talk.stop().await.unwrap();
        assert_eq!(talk.take(&result("Half of it", false)), [Said::Stopped]);
    }
}
