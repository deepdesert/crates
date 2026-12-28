//! How Codex answers. Its `app-server` is made for other programs to talk to:
//! one JSON message on each line, a question with a number and an answer with
//! the same one, and notices in between. It says who is signed in and how
//! much is left, and it signs in.

use super::chat::{Said, Setup, Step, Tools};
use super::usage::{Limit, Usage, name_for};
use super::{Login, Look, Model, PATIENCE, Tool, USAGE_PATIENCE, capital};
use serde_json::{Value, json};
use std::process::Stdio;
use time::OffsetDateTime;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

/// A conversation with the program. It ends when this is dropped.
pub(super) struct Talk {
    _child: Child,
    words: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    asked: u64,
}

impl Talk {
    /// Starts the program and greets it. It answers nothing before that.
    pub(super) async fn start(tool: &Tool) -> Option<Self> {
        tool.prepare().ok()?;
        let mut child = tool
            .command(&["app-server"])
            .stdin(Stdio::piped())
            .spawn()
            .ok()?;
        let (words, out) = (child.stdin.take()?, child.stdout.take()?);
        let mut talk = Self {
            _child: child,
            words,
            lines: BufReader::new(out).lines(),
            asked: 0,
        };
        let me = json!({"clientInfo": {
            "name": tool.app.name,
            "title": tool.app.title,
            "version": tool.app.version,
        }});
        talk.ask("initialize", me).await?.ok()?;
        talk.say(&json!({"method": "initialized"})).await?;
        Some(talk)
    }

    async fn say(&mut self, words: &Value) -> Option<()> {
        let line = format!("{words}\n");
        self.words.write_all(line.as_bytes()).await.ok()?;
        self.words.flush().await.ok()
    }

    /// The next message. `None` when the program has ended.
    async fn hear(&mut self) -> Option<Value> {
        loop {
            let line = self.lines.next_line().await.ok()??;
            if let Ok(message) = serde_json::from_str(&line) {
                return Some(message);
            }
        }
    }

    /// Asks one question and waits for its answer. A question that is turned
    /// down gives the program's words. `None` when the program has ended.
    pub(super) async fn ask(
        &mut self,
        question: &str,
        about: Value,
    ) -> Option<Result<Value, String>> {
        self.asked += 1;
        let number = self.asked;
        let mut words = json!({"id": number, "method": question});
        if !about.is_null() {
            words["params"] = about;
        }
        self.say(&words).await?;
        loop {
            let mut heard = self.hear().await?;
            if heard["id"] != number || heard.get("method").is_some() {
                continue;
            }
            return Some(match heard.get("error") {
                Some(error) => Err(error["message"].as_str().unwrap_or_default().to_string()),
                None => Ok(heard["result"].take()),
            });
        }
    }

    /// Waits for a notice of this name, and gives what it says.
    pub(super) async fn wait_for(&mut self, notice: &str) -> Option<Value> {
        loop {
            let mut heard = self.hear().await?;
            if heard["method"] == notice {
                return Some(heard["params"].take());
            }
        }
    }

    pub(super) async fn login(&mut self) -> Option<Login> {
        let about = json!({"refreshToken": false});
        let said = self.ask("account/read", about).await?.ok()?;
        Some(login_in(&said))
    }
}

/// Everything the program could do beside answering, switched off. What is left
/// is the web and the tools it is given. It could otherwise run programs, and
/// open any file even when it may write none.
fn only_the_web(setup: &Setup) -> Value {
    let off = [
        "shell_tool",
        "unified_exec",
        "unified_exec_tty",
        "shell_snapshot",
        "apps",
        "plugins",
        "remote_plugin",
        "plugin_sharing",
        "multi_agent",
        "multi_agent_v2",
        "image_generation",
        "view_image",
        "goals",
        "hooks",
        "memories",
        "skill_search",
        "skill_mcp_dependency_install",
        "tool_suggest",
        "browser_use",
        "browser_use_external",
        "browser_use_full_cdp_access",
        "in_app_browser",
        "computer_use",
        "in_app_chat",
        "in_app_local_automation",
        "sleep_tool",
        "workspace_dependencies",
        "code_mode_host",
    ];
    let off: serde_json::Map<String, Value> = off
        .iter()
        .map(|name| ((*name).to_string(), Value::Bool(false)))
        .collect();
    let mut own = serde_json::Map::new();
    if let Some(tools) = &setup.tools {
        let server = json!({
            "command": tools.program,
            "args": tools.words,
            "env": tools.environment,
        });
        own.insert(tools.name.clone(), server);
    }
    json!({
        "web_search": "live",
        "features": off,
        "agents": {"enabled": false},
        "skills": {"include_instructions": false, "bundled": {"enabled": false}},
        "project_doc_max_bytes": 0,
        "include_apps_instructions": false,
        "include_environment_context": false,
        "include_permissions_instructions": false,
        "mcp_servers": own,
    })
}

/// A conversation in which the program answers questions.
pub(super) struct Chat {
    talk: Talk,
    thread: String,
    /// The answer under way.
    turn: Option<String>,
    spoke: bool,
    stopped: bool,
    /// The app's own tools, when it gave any.
    tools: Option<Tools>,
    effort: Option<String>,
    /// The form of the answer, and what has come of it.
    form: Option<Value>,
    filled: String,
}

impl Chat {
    /// Starts a thread that is kept nowhere.
    pub(super) async fn start(tool: &Tool, setup: &Setup) -> Option<Result<Self, String>> {
        let mut talk = Talk::start(tool).await?;
        let mut about = json!({
            "ephemeral": true,
            "cwd": tool.app.work,
            "sandbox": "read-only",
            "approvalPolicy": "never",
            "baseInstructions": setup.briefing,
            "config": only_the_web(setup),
        });
        if let Some(model) = &setup.model {
            about["model"] = Value::String(model.clone());
        }
        Some(match talk.ask("thread/start", about).await? {
            Ok(said) => {
                let thread = said["thread"]["id"].as_str()?.to_string();
                Ok(Self {
                    talk,
                    thread,
                    turn: None,
                    spoke: false,
                    stopped: false,
                    tools: setup.tools.clone(),
                    effort: setup.effort.clone(),
                    form: setup.form.clone(),
                    filled: String::new(),
                })
            }
            Err(why) => Err(why),
        })
    }

    pub(super) async fn ask(&mut self, question: &str) -> Option<()> {
        self.spoke = false;
        self.stopped = false;
        self.turn = None;
        let input = json!([{"type": "text", "text": question}]);
        self.talk.asked += 1;
        self.filled.clear();
        let mut about = json!({"threadId": self.thread, "input": input});
        if let Some(form) = &self.form {
            about["outputSchema"] = form.clone();
        }
        if let Some(effort) = &self.effort {
            about["effort"] = Value::String(effort.clone());
        }
        let words = json!({"id": self.talk.asked, "method": "turn/start", "params": about});
        self.talk.say(&words).await
    }

    pub(super) async fn stop(&mut self) -> Option<()> {
        self.stopped = true;
        // Before the answer has begun there is nothing to name: it is stopped
        // as soon as it has.
        let Some(turn) = self.turn.clone() else {
            return Some(());
        };
        self.talk.asked += 1;
        let about = json!({"threadId": self.thread, "turnId": turn});
        let words = json!({"id": self.talk.asked, "method": "turn/interrupt", "params": about});
        self.talk.say(&words).await
    }

    /// The next message, and what it means for the conversation. `None` when
    /// the program has ended.
    pub(super) async fn hear(&mut self) -> Option<Value> {
        self.talk.hear().await
    }

    /// The app's tools, when it is one of them that is used here.
    fn own(&self, item: &Value) -> Option<&Tools> {
        let own = |tools: &&Tools| item["type"] == "mcpToolCall" && item["server"] == tools.name;
        self.tools.as_ref().filter(own)
    }

    pub(super) async fn take(&mut self, heard: Value) -> Vec<Said> {
        let about = &heard["params"];
        let method = heard["method"].as_str();
        if let (Some(_), Some(number)) = (method, heard.get("id")) {
            // It asks for something, such as an approval. Nothing is given.
            let error = json!({"code": -32601, "message": "This is not available here."});
            let _ = self.talk.say(&json!({"id": number, "error": error})).await;
            return Vec::new();
        }
        match method {
            None => match heard.get("error") {
                Some(error) if self.turn.is_none() => {
                    vec![Said::Failed(
                        error["message"].as_str().unwrap_or_default().to_string(),
                    )]
                }
                _ => Vec::new(),
            },
            Some("turn/started") => {
                self.turn = text(&about["turn"]["id"]);
                if self.stopped {
                    let _ = self.stop().await;
                }
                Vec::new()
            }
            // The last message is the one that has the form.
            Some("item/started")
                if about["item"]["type"] == "agentMessage" && self.form.is_some() =>
            {
                self.filled.clear();
                Vec::new()
            }
            Some("item/started") if about["item"]["type"] == "agentMessage" && self.spoke => {
                vec![Said::Words("\n\n".to_string())]
            }
            Some("item/started") => {
                let item = &about["item"];
                match (self.own(item), item["tool"].as_str()) {
                    (Some(tools), Some(name)) => {
                        vec![Said::Step(Step::asked(tools, name, &item["arguments"]))]
                    }
                    _ => Vec::new(),
                }
            }
            // What the app's own tools answered.
            Some("item/completed") if self.own(&about["item"]).is_some() => match self.form {
                Some(_) => super::claude::told(&about["item"]["result"]["content"]),
                None => Vec::new(),
            },
            // What was searched for is known when the search is over.
            Some("item/completed") if about["item"]["type"] == "webSearch" => {
                let action = &about["item"]["action"];
                // Looking for a word on an open page is no step of its own.
                if action["type"]
                    .as_str()
                    .is_some_and(|kind| kind.starts_with("find"))
                {
                    return Vec::new();
                }
                let words = text(&action["queries"][0])
                    .or_else(|| text(&action["query"]))
                    .or_else(|| text(&about["item"]["query"]));
                let step = match text(&action["url"]) {
                    Some(address) => Some(Step::Read(address)),
                    None => words.map(Step::Searched),
                };
                step.into_iter().map(Said::Step).collect()
            }
            Some("item/agentMessage/delta") => match about["delta"].as_str() {
                Some(words) if self.form.is_some() => {
                    self.filled.push_str(words);
                    Vec::new()
                }
                Some(words) => {
                    self.spoke = true;
                    vec![Said::Words(words.to_string())]
                }
                None => Vec::new(),
            },
            Some("turn/completed") => {
                self.turn = None;
                let ended = &about["turn"];
                if ended["status"] == "completed" && self.form.is_some() {
                    return vec![Said::Form(std::mem::take(&mut self.filled)), Said::Done];
                }
                vec![match ended["status"].as_str() {
                    Some("completed") => Said::Done,
                    Some("interrupted") => Said::Stopped,
                    _ => {
                        let why = text(&ended["error"]["message"]);
                        let why = why.unwrap_or("The answer could not be finished.".to_string());
                        Said::Failed(why)
                    }
                }]
            }
            _ => Vec::new(),
        }
    }
}

/// The models of the login. The program gives them a page at a time.
pub(super) async fn models(tool: &Tool) -> Option<Vec<Model>> {
    /// More pages than any list of models has.
    const PAGES: usize = 10;
    let asked = async {
        let mut talk = Talk::start(tool).await?;
        let (mut models, mut next) = (Vec::new(), Value::Null);
        for _ in 0..PAGES {
            let about = if next.is_null() {
                json!({})
            } else {
                json!({"cursor": next})
            };
            let said = talk.ask("model/list", about).await?.ok()?;
            models.extend(models_in(&said["data"]));
            next = said["nextCursor"].clone();
            if next.is_null() {
                break;
            }
        }
        Some(models)
    };
    let models = tokio::time::timeout(PATIENCE, asked).await.ok()??;
    (!models.is_empty()).then_some(models)
}

fn models_in(said: &Value) -> Vec<Model> {
    let list = said.as_array().map_or(&[][..], Vec::as_slice);
    list.iter()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| {
            let id = text(&m["model"]).or_else(|| text(&m["id"]))?;
            let efforts = m["supportedReasoningEfforts"].as_array();
            Some(Model {
                name: text(&m["displayName"]).unwrap_or_else(|| id.clone()),
                about: text(&m["description"]).unwrap_or_default(),
                efforts: efforts
                    .into_iter()
                    .flatten()
                    .filter_map(|effort| text(&effort["reasoningEffort"]))
                    .collect(),
                usual: m["isDefault"] == true,
                earlier: false,
                id,
            })
        })
        .collect()
}

pub(super) async fn look(tool: &Tool) -> Option<Look> {
    let looked = async {
        let mut talk = Talk::start(tool).await?;
        let login = talk.login().await?;
        let mut usage = None;
        if login.signed_in {
            let said = talk.ask("account/rateLimits/read", Value::Null).await;
            usage = said.and_then(Result::ok).map(|said| limits_in(&said));
        }
        Some(Look { login, usage })
    };
    tokio::time::timeout(USAGE_PATIENCE, looked).await.ok()?
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn login_in(said: &Value) -> Login {
    let account = &said["account"];
    match account["type"].as_str() {
        None => Login::default(),
        Some("chatgpt") => {
            let workspace = text(&account["workspaceName"]);
            Login {
                signed_in: true,
                email: text(&account["email"]),
                organization: workspace.clone(),
                organization_id: workspace,
                plan: account["planType"].as_str().and_then(plan_name),
            }
        }
        // A key, or an account at a cloud, which pays by use.
        Some(_) => Login {
            signed_in: true,
            ..Login::default()
        },
    }
}

fn plan_name(plan: &str) -> Option<String> {
    Some(match plan {
        "unknown" => return None,
        "prolite" => "Pro Lite".to_string(),
        "promax" => "Pro Max".to_string(),
        "edu" | "edu_plus" | "edu_pro" => "Edu".to_string(),
        p if p.starts_with("self_serve_business") => "Business".to_string(),
        p if p.starts_with("ent") => "Enterprise".to_string(),
        p => return capital(&p.replace('_', " ")),
    })
}

/// The limits of the plan first, and then those of single models.
fn limits_in(said: &Value) -> Usage {
    let main = &said["rateLimits"];
    let mut limits = windows(main, None);
    if let Some(all) = said["rateLimitsByLimitId"].as_object() {
        for (id, other) in all {
            if main["limitId"].as_str() != Some(id) {
                let name = text(&other["limitName"]).unwrap_or_else(|| id.clone());
                limits.extend(windows(other, Some(&name)));
            }
        }
    }
    Usage { limits }
}

/// The one or two limits of an answer. `model` names the model they are on.
fn windows(said: &Value, model: Option<&str>) -> Vec<Limit> {
    let both: Vec<&Value> = ["primary", "secondary"]
        .into_iter()
        .map(|name| &said[name])
        .filter(|window| window.is_object())
        .collect();
    both.iter()
        .filter_map(|window| {
            let time = window["windowDurationMins"].as_i64().map(name_for);
            let name = match (model, time) {
                (None, time) => time.unwrap_or_else(|| "Plan".to_string()),
                (Some(model), Some(time)) if both.len() > 1 => {
                    format!("{model}, {}", time.to_lowercase())
                }
                (Some(model), _) => model.to_string(),
            };
            Some(Limit {
                name,
                used: window["usedPercent"].as_f64()?.clamp(0.0, 100.0),
                resets: None,
                resets_at: window["resetsAt"]
                    .as_i64()
                    .and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok()),
                one_model: model.is_some(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn a_login_is_read_from_what_the_program_says() {
        let said = json!({"requiresOpenaiAuth": true, "account": {
            "type": "chatgpt", "email": "a@example.com", "planType": "prolite",
            "workspaceName": null}});
        let login = login_in(&said);
        assert!(login.signed_in);
        assert_eq!(login.email.as_deref(), Some("a@example.com"));
        assert_eq!(login.plan.as_deref(), Some("Pro Lite"));
        assert_eq!(login.organization_id, None);
        let key = json!({"account": {"type": "apiKey"}});
        assert!(login_in(&key).signed_in);
        for out in [json!({"account": null}), json!({})] {
            assert_eq!(login_in(&out), Login::default());
        }
        for (plan, name) in [
            ("plus", Some("Plus")),
            ("promax", Some("Pro Max")),
            ("self_serve_business_prolite", Some("Business")),
            ("enterprise_cbp_automation", Some("Enterprise")),
            ("unknown", None),
        ] {
            assert_eq!(plan_name(plan).as_deref(), name);
        }
    }

    #[test]
    fn the_limits_of_the_plan_come_before_those_of_a_model() {
        let window = |used: i64, minutes: i64| {
            json!({"usedPercent": used, "windowDurationMins": minutes,
                "resetsAt": 1_798_931_592})
        };
        let plan = json!({"limitId": "codex", "limitName": null,
            "primary": window(12, 300), "secondary": window(40, 10_080)});
        let said = json!({"rateLimits": plan, "rateLimitsByLimitId": {
            "codex": plan,
            "codex_other": {"limitId": "codex_other", "limitName": "Small",
                "primary": window(90, 10_080), "secondary": null}}});
        let usage = limits_in(&said);
        let names: Vec<_> = usage.limits.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Session", "Weekly", "Small"]);
        assert_eq!(usage.tightest().unwrap().used, 40.0);
        assert_eq!(
            usage.limits[0].resets_at,
            Some(datetime!(2027-01-02 23:13:12 UTC))
        );
        // A login that pays by use has none.
        let none = json!({"rateLimits": {"primary": null, "secondary": null}});
        assert_eq!(limits_in(&none), Usage::default());
    }

    /// A made-up `app-server` that gives its models on two pages.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_models_come_page_by_page_without_the_hidden_ones() {
        use super::super::tests::made_up;
        use crate::{App, Provider};
        let root = tempfile::tempdir().unwrap();
        let app = App::new("made-up", "Made Up", "1.0.0", root.path().join("app"));
        let script = r#"while read -r line; do
  id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  case "$line" in
    *'"initialize"'*) echo "{\"id\":$id,\"result\":{}}" ;;
    *cursor*) echo "{\"id\":$id,\"result\":{\"data\":[{\"model\":\"b\"}],\"nextCursor\":null}}" ;;
    *'model/list'*) echo "{\"id\":$id,\"result\":{\"data\":[{\"model\":\"a\",\"displayName\":\"A\",\"isDefault\":true,\"supportedReasoningEfforts\":[{\"reasoningEffort\":\"low\"}]},{\"model\":\"x\",\"hidden\":true}],\"nextCursor\":\"2\"}}" ;;
  esac
done"#;
        let file = made_up(root.path(), Provider::Codex, script);
        let codex = Tool::new(Provider::Codex, file, &app, None);
        let models = codex.models().await.unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!((models[0].name.as_str(), models[0].usual), ("A", true));
        assert_eq!(models[0].efforts, ["low"]);
        // One without a name goes by what the program calls it.
        assert_eq!((models[1].name.as_str(), models[1].usual), ("b", false));
    }

    /// A made-up `app-server`: it reads questions and answers from a list.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_program_is_greeted_and_then_asked() {
        use super::super::tests::made_up;
        use crate::{App, Provider};
        let root = tempfile::tempdir().unwrap();
        let app = App::new("made-up", "Made Up", "1.0.0", root.path().join("app"));
        let script = r#"greeted=no
while read -r line; do
  id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  case "$line" in
    *'"name":"made-up"'*) echo 'a line that is no message'; echo "{\"id\":$id,\"result\":{}}" ;;
    *'"initialized"'*) greeted=yes; echo '{"method":"some/notice","params":{}}' ;;
    *'account/read'*) [ $greeted = yes ] && echo "{\"id\":$id,\"result\":{\"account\":ACCOUNT}}" ;;
    *'rateLimits/read'*) echo "{\"id\":$id,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":7,\"windowDurationMins\":10080}}}}" ;;
  esac
done"#;
        let with = |account: &str| {
            let script = script.replace("ACCOUNT", &account.replace('"', "\\\""));
            let file = made_up(root.path(), Provider::Codex, &script);
            Tool::new(Provider::Codex, file, &app, Some("one"))
        };
        let account = r#"{"type":"chatgpt","email":"a@example.com","planType":"plus"}"#;
        let looked = look(&with(account)).await.unwrap();
        assert_eq!(looked.login.plan.as_deref(), Some("Plus"));
        assert_eq!(looked.usage.unwrap().limits[0].used, 7.0);
        // Signed out, the quota is not asked for.
        let looked = look(&with("null")).await.unwrap();
        assert_eq!(looked, Look::default());
        // One that ends at once does not answer.
        let file = made_up(root.path(), Provider::Codex, "exit 0");
        let gone = Tool::new(Provider::Codex, file, &app, None);
        assert_eq!(look(&gone).await, None);
    }

    /// A conversation with a made-up `app-server`, which keeps what it is told.
    #[cfg(unix)]
    async fn chat(root: &std::path::Path, form: bool) -> Result<Chat, String> {
        use super::super::tests::made_up;
        use crate::{App, Provider};
        let app = App::new("made-up", "Made Up", "1.0.0", root.join("app"));
        let script = r#"while read -r line; do
  printf '%s\n' "$line" >> "$(dirname "$0")/heard"
  id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  case "$line" in
    *'"initialize"'*) echo "{\"id\":$id,\"result\":{}}" ;;
    *'"model":"none"'*) echo "{\"id\":$id,\"error\":{\"message\":\"There is no such model\"}}" ;;
    *'thread/start'*) echo "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"t1\"}}}" ;;
  esac
done"#;
        let tool = Tool::new(
            Provider::Codex,
            made_up(root, Provider::Codex, script),
            &app,
            None,
        );
        let setup = Setup {
            tools: Some(Tools {
                name: "stocks".to_string(),
                ..Tools::default()
            }),
            form: form.then(|| json!({"type": "object"})),
            model: (!form)
                .then(|| "none".to_string())
                .filter(|_| root.join("odd").exists()),
            ..Setup::default()
        };
        Chat::start(&tool, &setup).await.unwrap()
    }

    /// Waits until the program was told all of these.
    #[cfg(unix)]
    async fn heard(root: &std::path::Path, parts: &[&str]) {
        for _ in 0..100 {
            let heard = std::fs::read_to_string(root.join("heard")).unwrap();
            if parts.iter().all(|part| heard.contains(part)) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("the program was not told {parts:?}");
    }

    fn notice(method: &str, about: Value) -> Value {
        json!({"method": method, "params": about})
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn what_codex_looks_up_on_the_web_is_told_once_it_is_over() {
        let root = tempfile::tempdir().unwrap();
        let mut chat = chat(root.path(), false).await.unwrap();
        let searched = |words: &str| vec![Said::Step(Step::Searched(words.to_string()))];
        for (action, said) in [
            (
                json!({"type": "search", "queries": ["one", "two"]}),
                searched("one"),
            ),
            (
                json!({"type": "search", "query": "three"}),
                searched("three"),
            ),
            (
                json!({"type": "open_page", "url": "https://example.com/a"}),
                vec![Said::Step(Step::Read("https://example.com/a".to_string()))],
            ),
            // Looking for a word on a page that is open is no step of its own.
            (json!({"type": "find_in_page", "pattern": "x"}), Vec::new()),
            (json!({}), searched("the whole")),
        ] {
            let item = json!({"type": "webSearch", "query": "the whole", "action": action});
            let heard = notice("item/completed", json!({"item": item}));
            assert_eq!(chat.take(heard).await, said);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_answer_of_codex_in_a_form_is_its_last_message() {
        let root = tempfile::tempdir().unwrap();
        let mut chat = chat(root.path(), true).await.unwrap();
        chat.ask("Look through it").await.unwrap();
        let began = notice("turn/started", json!({"turn": {"id": "u1"}}));
        assert!(chat.take(began).await.is_empty());
        let message = || notice("item/started", json!({"item": {"type": "agentMessage"}}));
        let piece = |words: &str| notice("item/agentMessage/delta", json!({"delta": words}));
        // A first message says what it is about to do. The form is in the last.
        for heard in [
            message(),
            piece("I will look."),
            message(),
            piece("{\"a\""),
            piece(":1}"),
        ] {
            assert!(chat.take(heard).await.is_empty());
        }
        let answer = json!({"type": "mcpToolCall", "server": "stocks", "tool": "quote",
            "result": {"content": [{"text": "SPY is up"}]}});
        let told = chat
            .take(notice("item/completed", json!({"item": answer})))
            .await;
        assert_eq!(told, [Said::Told("SPY is up".to_string())]);
        let done = notice("turn/completed", json!({"turn": {"status": "completed"}}));
        let form = Said::Form("{\"a\":1}".to_string());
        assert_eq!(chat.take(done).await, [form, Said::Done]);
        heard(root.path(), &["outputSchema"]).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn nothing_is_given_to_codex_and_a_refusal_ends_the_answer() {
        let root = tempfile::tempdir().unwrap();
        let mut chat = chat(root.path(), false).await.unwrap();
        // It asks for leave to run something.
        let asks = json!({"id": 7, "method": "item/commandExecution/requestApproval"});
        assert!(chat.take(asks).await.is_empty());
        // Stopped before it began, it is stopped as soon as it does.
        chat.ask("Anything?").await.unwrap();
        chat.stop().await.unwrap();
        let began = notice("turn/started", json!({"turn": {"id": "u1"}}));
        assert!(chat.take(began).await.is_empty());
        let ended = notice("turn/completed", json!({"turn": {"status": "interrupted"}}));
        assert_eq!(chat.take(ended).await, [Said::Stopped]);
        // A question that is turned down has no answer to wait for.
        let no = json!({"id": 9, "error": {"message": "Usage limit reached"}});
        let failed = Said::Failed("Usage limit reached".to_string());
        assert_eq!(chat.take(no).await, [failed]);
        let failed = notice("turn/completed", json!({"turn": {"status": "failed"}}));
        let why = Said::Failed("The answer could not be finished.".to_string());
        assert_eq!(chat.take(failed).await, [why]);
        for nothing in [json!({"id": 1, "result": {}}), notice("other", json!({}))] {
            assert!(chat.take(nothing).await.is_empty());
        }
        let told = ["This is not available here.", "turn/interrupt"];
        heard(root.path(), &told).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_model_that_codex_does_not_have_is_refused_in_its_words() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("odd"), "").unwrap();
        let why = chat(root.path(), false).await.err();
        assert_eq!(why.as_deref(), Some("There is no such model"));
    }

    #[test]
    fn a_limit_on_a_model_goes_by_its_name_and_its_time() {
        assert_eq!(plan_name("edu_plus").as_deref(), Some("Edu"));
        let window = |minutes: i64| json!({"usedPercent": 1, "windowDurationMins": minutes});
        let said = json!({"primary": window(300), "secondary": window(10_080)});
        let names: Vec<_> = windows(&said, Some("Small"))
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, ["Small, session", "Small, weekly"]);
        let unknown = json!({"primary": {"usedPercent": 1}});
        assert_eq!(windows(&unknown, None)[0].name, "Plan");
    }
}
