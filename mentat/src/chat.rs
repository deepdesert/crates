//! A conversation with Claude Code or Codex.
//!
//! The program runs for as long as the conversation goes on. It has the web and
//! the [`Tools`] that the app gives it, and none of what it can do besides: it
//! runs no program, opens no file, and knows nothing of the user's own setup of
//! it. It keeps nothing of the conversation either. The app keeps it, and hands
//! it over when it goes on later or with the other program.
//!
//! ```no_run
//! # use mentat::{App, Provider, Tool, chat};
//! # use futures_util::StreamExt;
//! # async fn ask(claude: Tool) {
//! let (ask, asks) = tokio::sync::mpsc::unbounded_channel();
//! let setup = chat::Setup {
//!     briefing: "Answer in one sentence.".to_string(),
//!     ..chat::Setup::default()
//! };
//! let mut answer = Box::pin(chat::open(claude, setup, asks));
//! let _ = ask.send(chat::Ask::Question("What is a mentat?".to_string()));
//! while let Some(said) = answer.next().await {
//!     match said {
//!         chat::Said::Words(words) => print!("{words}"),
//!         said if said.ends() => break,
//!         _ => {}
//!     }
//! }
//! # }
//! ```

use super::{Provider, Tool, capital, claude, codex};
use futures_util::{Stream, stream};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

/// How long the program may say nothing while it owes an answer.
const PATIENCE: Duration = Duration::from_secs(240);
/// How long it may take to get going, and to take a question.
const START: Duration = Duration::from_secs(60);
/// How much of an earlier conversation is handed over, in characters.
const EARLIER: usize = 24_000;

/// Tools of the app's own: a program that speaks the Model Context Protocol on
/// its standard input and output. The AI program starts it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tools {
    /// The name they go by with the AI program, in small letters, such as
    /// `stocks`.
    pub name: String,
    /// Its file. An app can give its own.
    pub program: PathBuf,
    /// What it is started with.
    pub words: Vec<String>,
    /// What it finds in its environment.
    pub environment: BTreeMap<String, String>,
    /// The arguments that come first when the use of a tool is told in a
    /// [`Step`], such as `symbol` before `range`. The others follow by name.
    pub first: Vec<String>,
}

/// What a conversation starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// What the program is told first.
    pub briefing: String,
    /// What the one who asks is called where the program is told of them, such
    /// as `user`.
    pub person: String,
    /// The app's own tools. Without them the program has the web only.
    pub tools: Option<Tools>,
    /// The model, by the program's name for it: the `id` of a
    /// [`Model`](crate::Model). Without it, the plan's own.
    pub model: Option<String>,
    /// How hard the model is to think, by one of its `efforts`. Without it, as
    /// the program sees fit.
    pub effort: Option<String>,
    /// What was said before, oldest first.
    pub earlier: Vec<Line>,
    /// The form an answer has to have, as a JSON Schema. Without it, it is
    /// words.
    pub form: Option<Value>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            briefing: String::new(),
            person: "user".to_string(),
            tools: None,
            model: None,
            effort: None,
            earlier: Vec::new(),
            form: None,
        }
    }
}

/// One question or answer of a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Whether the person wrote it, and not the program.
    pub by_person: bool,
    pub text: String,
}

/// What goes into a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// The next question.
    Question(String),
    /// The answer under way is not wanted any more.
    Stop,
}

/// Something the program looks up for an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// One of the app's own tools was used, and what it was asked about.
    Asked { name: String, about: String },
    /// The web was searched for this.
    Searched(String),
    /// This page was read.
    Read(String),
}

impl Step {
    /// The use of one of the app's tools, with what goes with it in a few
    /// words.
    pub(super) fn asked(tools: &Tools, name: &str, with: &Value) -> Self {
        let mut with: Vec<(&String, &Value)> = with.as_object().into_iter().flatten().collect();
        let place = |name: &String| tools.first.iter().position(|first| first == name);
        with.sort_by_key(|(name, _)| place(name).unwrap_or(tools.first.len()));
        let words = |value: &Value| match value {
            Value::String(text) => Some(text.clone()),
            Value::Array(list) => {
                let words: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
                Some(words.join(", "))
            }
            _ => None,
        };
        let about: Vec<String> = with.iter().filter_map(|(_, value)| words(value)).collect();
        Step::Asked {
            name: name.to_string(),
            about: about.join(", "),
        }
    }
}

/// What comes out of a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// The next piece of the answer.
    Words(String),
    /// Something is looked up.
    Step(Step),
    /// What one of the app's own tools answered. It is handed on only when a
    /// form was asked for, so that the app can hold the answer against it.
    Told(String),
    /// The whole answer, in the form that was asked for.
    Form(String),
    /// The answer is complete.
    Done,
    /// It was stopped.
    Stopped,
    /// There is no answer, or no end to it, and why.
    Failed(String),
}

impl Said {
    /// Whether the answer is over with this.
    pub fn ends(&self) -> bool {
        matches!(self, Said::Done | Said::Stopped | Said::Failed(_))
    }
}

enum Talk {
    Claude(Box<claude::Talk>),
    Codex(Box<codex::Chat>),
}

struct Running {
    tool: Tool,
    /// What was said before grows in it with each answer, for a program that
    /// has to be started again.
    setup: Setup,
    asks: UnboundedReceiver<Ask>,
    /// The questions that came while an answer was under way.
    waiting: VecDeque<String>,
    talk: Option<Talk>,
    /// The question under way, and the words of its answer so far.
    question: String,
    answer: String,
    /// What has still to be handed on.
    ready: VecDeque<Said>,
    /// Whether an answer is owed.
    owes: bool,
}

/// The first question with what was said before it.
fn with_earlier(person: &str, earlier: &[Line], question: &str) -> String {
    if earlier.is_empty() {
        return question.to_string();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut size = 0;
    for line in earlier.iter().rev() {
        size += line.text.len();
        if size > EARLIER {
            break;
        }
        let who = capital(person).filter(|_| line.by_person);
        let who = who.as_deref().unwrap_or("You");
        lines.push(format!("{who}: {}", line.text));
    }
    lines.reverse();
    format!(
        "This conversation began earlier. What was said, for you to go on from:\n\n{}\n\nWhat it \
         says can be old by now, so look it up again. The {person} now writes:\n\n{question}",
        lines.join("\n\n")
    )
}

/// Starts a program for a conversation, or says why there is none.
async fn start(tool: &Tool, setup: &Setup) -> Result<Talk, String> {
    let name = tool.provider().program_title();
    let gone = format!("{name} could not be started.");
    match tool.provider() {
        Provider::Claude => claude::Talk::start(tool, setup)
            .map(|talk| Talk::Claude(Box::new(talk)))
            .ok_or(gone),
        Provider::Codex => codex::Chat::start(tool, setup)
            .await
            .ok_or(gone)?
            .map(|chat| Talk::Codex(Box::new(chat))),
        Provider::Antigravity => Err(format!("{name} cannot answer here yet.")),
    }
}

impl Running {
    /// Starts the program. It can be stopped while that takes its time. Without
    /// a program, gives what is said in place of an answer.
    async fn begin(&mut self) -> Result<Talk, Said> {
        let starting = tokio::time::timeout(START, start(&self.tool, &self.setup));
        tokio::pin!(starting);
        loop {
            tokio::select! {
                started = &mut starting => return match started {
                    Ok(started) => started.map_err(Said::Failed),
                    Err(_) => {
                        let name = self.tool.provider().program_title();
                        let why = format!("{name} took too long to start. Ask again.");
                        Err(Said::Failed(why))
                    }
                },
                ask = self.asks.recv() => match ask {
                    Some(Ask::Question(question)) => self.waiting.push_back(question),
                    Some(Ask::Stop) | None => return Err(Said::Stopped),
                },
            }
        }
    }

    async fn ask(&mut self, question: String) {
        self.question = question;
        self.answer.clear();
        // A program that ended after its last answer takes no question any
        // more. Another one is started then, and is told what was said.
        for _ in 0..2 {
            let mut words = self.question.clone();
            if self.talk.is_none() {
                match self.begin().await {
                    Ok(talk) => self.talk = Some(talk),
                    Err(said) => {
                        self.ready.push_back(said);
                        return;
                    }
                }
                words = with_earlier(&self.setup.person, &self.setup.earlier, &words);
            }
            let asking = async {
                match &mut self.talk {
                    Some(Talk::Claude(talk)) => talk.ask(&words).await,
                    Some(Talk::Codex(chat)) => chat.ask(&words).await,
                    None => None,
                }
            };
            if let Ok(Some(())) = tokio::time::timeout(START, asking).await {
                self.owes = true;
                return;
            }
            self.talk = None;
        }
        self.owes = true;
        self.lost();
    }

    async fn stop(&mut self) {
        let stopped = match &mut self.talk {
            _ if !self.owes => Some(()),
            Some(Talk::Claude(talk)) => talk.stop().await,
            Some(Talk::Codex(chat)) => chat.stop().await,
            None => Some(()),
        };
        if stopped.is_none() {
            self.lost();
        }
    }

    /// The program has ended on its own.
    fn lost(&mut self) {
        self.talk = None;
        if std::mem::take(&mut self.owes) {
            let name = self.tool.provider().program_title();
            let why = format!("{name} ended before the answer did. Ask again.");
            self.ready.push_back(Said::Failed(why));
        }
    }

    /// Keeps what was said, for a program that has to be started again. A
    /// question that got no word of an answer is left out.
    fn keep(&mut self, said: &Said) {
        if let Said::Words(words) | Said::Form(words) = said {
            self.answer.push_str(words);
        }
        if !said.ends() {
            return;
        }
        self.owes = false;
        let question = std::mem::take(&mut self.question);
        let answer = std::mem::take(&mut self.answer);
        if !answer.trim().is_empty() {
            for (by_person, text) in [(true, question), (false, answer)] {
                self.setup.earlier.push(Line { by_person, text });
            }
        }
    }

    /// What comes out next. `None` when nobody asks any more.
    async fn next(&mut self) -> Option<Said> {
        loop {
            if let Some(said) = self.ready.pop_front() {
                self.keep(&said);
                return Some(said);
            }
            if !self.owes
                && let Some(question) = self.waiting.pop_front()
            {
                self.ask(question).await;
                continue;
            }
            let owes = self.owes;
            // Reading can be broken off at any time without losing a line. What
            // a line leads to is done after that.
            let heard = async {
                match &mut self.talk {
                    Some(Talk::Claude(talk)) => talk.hear().await.map(Heard::Line),
                    Some(Talk::Codex(chat)) => chat.hear().await.map(Heard::Message),
                    None => std::future::pending().await,
                }
            };
            let heard = tokio::select! {
                ask = self.asks.recv() => {
                    match ask? {
                        Ask::Question(question) => self.waiting.push_back(question),
                        Ask::Stop => self.stop().await,
                    }
                    continue;
                }
                heard = heard => heard,
                () = tokio::time::sleep(PATIENCE), if owes => None,
            };
            let said = match (heard, &mut self.talk) {
                (Some(Heard::Line(line)), Some(Talk::Claude(talk))) => talk.take(&line),
                (Some(Heard::Message(message)), Some(Talk::Codex(chat))) => {
                    chat.take(message).await
                }
                _ => {
                    self.lost();
                    continue;
                }
            };
            self.ready.extend(said);
        }
    }
}

/// What a program says, as it comes.
enum Heard {
    Line(String),
    Message(Value),
}

/// Opens a conversation. The program starts with the first question. It ends
/// when the stream is dropped, or when nobody can ask any more. A program that
/// ends by itself is started again with the next question, and is told what was
/// said. A question that comes while an answer is under way waits for its end.
pub fn open(
    tool: Tool,
    setup: Setup,
    asks: UnboundedReceiver<Ask>,
) -> impl Stream<Item = Said> + Send {
    let running = Running {
        tool,
        setup,
        asks,
        waiting: VecDeque::new(),
        talk: None,
        question: String::new(),
        answer: String::new(),
        ready: VecDeque::new(),
        owes: false,
    };
    stream::unfold(running, |mut running| async move {
        let said = running.next().await?;
        Some((said, running))
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::tests::made_up;
    use super::*;
    use crate::App;
    use futures_util::StreamExt;
    use serde_json::json;
    use std::path::Path;
    use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

    /// A made-up `claude` that answers each question by what is in it, whatever
    /// was said before.
    const CLAUDE: &str = r##"echo "$@" > "$(dirname "$0")/words"
say() { printf '%s\n' "$1"; }
words() { say "{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"$1\"}}}"; }
while read -r line; do
  printf '%s\n' "$line" >> "$(dirname "$0")/heard"
  case "${line##*now writes:}" in
    *interrupt*) say '{"type":"result","subtype":"error_during_execution","is_error":true}' ;;
    *long*) words 'It began' ;;
    *limit*) say '{"type":"result","subtype":"success","is_error":true,"result":"You have hit your limit"}' ;;
    *leave*) exit 0 ;;
    *goodbye*|*deaf*)
      words 'Bye.'
      say '{"type":"result","subtype":"success","is_error":false,"result":"Bye."}'
      case "$line" in *deaf*) exec <&-; sleep 3 ;; esac
      exit 0 ;;
    *)
      say 'a line that is no message'
      say '{"type":"system","subtype":"init"}'
      say '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"mcp__stocks__history","input":{"range":"1y","symbol":"SPY"}}]}}'
      words 'One.'
      say '{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"text"}}}'
      words 'Two.'
      say '{"type":"stream_event","parent_tool_use_id":"x","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"a helper"}}}'
      say '{"type":"result","subtype":"success","is_error":false,"result":"One.Two."}' ;;
  esac
done"##;

    /// A made-up `codex` that does the same through its app server.
    const CODEX: &str = r##"say() { printf '%s\n' "$1"; }
while read -r line; do
  printf '%s\n' "$line" >> "$(dirname "$0")/heard"
  id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  case "$line" in
    *'"initialize"'*) say "{\"id\":$id,\"result\":{}}" ;;
    *thread/start*) say "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"t\"}}}" ;;
    *turn/interrupt*) say '{"method":"turn/completed","params":{"turn":{"status":"interrupted"}}}' ;;
    *turn/start*)
      say "{\"id\":$id,\"result\":{}}"
      say '{"method":"turn/started","params":{"turn":{"id":"u"}}}'
      case "${line##*now writes:}" in
        *long*) say '{"method":"item/agentMessage/delta","params":{"delta":"It began"}}' ;;
        *limit*) say '{"method":"turn/completed","params":{"turn":{"status":"failed","error":{"message":"You have hit your limit"}}}}' ;;
        *leave*) exit 0 ;;
        *goodbye*|*deaf*)
          say '{"method":"item/agentMessage/delta","params":{"delta":"Bye."}}'
          say '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
          case "$line" in *deaf*) exec <&-; sleep 3 ;; esac
          exit 0 ;;
        *)
          say '{"id":7,"method":"item/tool/requestUserInput","params":{}}'
          say '{"method":"item/started","params":{"item":{"type":"mcpToolCall","server":"stocks","tool":"history","arguments":{"range":"1y","symbol":"SPY"}}}}'
          say '{"method":"item/started","params":{"item":{"type":"agentMessage"}}}'
          say '{"method":"item/agentMessage/delta","params":{"delta":"One."}}'
          say '{"method":"item/started","params":{"item":{"type":"agentMessage"}}}'
          say '{"method":"item/agentMessage/delta","params":{"delta":"Two."}}'
          say '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}' ;;
      esac ;;
  esac
done"##;

    fn setup(earlier: Vec<Line>) -> Setup {
        Setup {
            briefing: "Be short.".to_string(),
            person: "guest".to_string(),
            tools: Some(Tools {
                name: "stocks".to_string(),
                program: "/nowhere/made-up".into(),
                words: vec!["tools".to_string()],
                environment: BTreeMap::new(),
                first: vec!["symbol".to_string()],
            }),
            earlier,
            ..Setup::default()
        }
    }

    fn app(root: &Path) -> App {
        App::new("made-up", "Made Up", "1.0.0", root.join("app"))
    }

    type Heard = std::pin::Pin<Box<dyn Stream<Item = Said> + Send>>;

    fn talk(
        root: &tempfile::TempDir,
        provider: Provider,
        setup: Setup,
    ) -> (UnboundedSender<Ask>, Heard) {
        let script = if provider == Provider::Claude {
            CLAUDE
        } else {
            CODEX
        };
        let file = made_up(root.path(), provider, script);
        let tool = Tool::new(provider, file, &app(root.path()), Some("one"));
        let (ask, asks) = unbounded_channel();
        (ask, Box::pin(open(tool, setup, asks)))
    }

    /// Everything that is said up to the end of the answer.
    async fn answer(heard: &mut Heard) -> Vec<Said> {
        let mut all = Vec::new();
        while let Some(said) = heard.next().await {
            let ends = said.ends();
            all.push(said);
            if ends {
                break;
            }
        }
        all
    }

    fn question(words: &str) -> Ask {
        Ask::Question(words.to_string())
    }

    #[tokio::test]
    async fn an_answer_comes_in_pieces_with_what_was_looked_up() {
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, setup(Vec::new()));
            ask.send(question("What moved?")).unwrap();
            let said = answer(&mut heard).await;
            let step = Step::Asked {
                name: "history".to_string(),
                about: "SPY, 1y".to_string(),
            };
            let words = |w: &str| Said::Words(w.to_string());
            assert_eq!(
                said,
                [
                    Said::Step(step),
                    words("One."),
                    words("\n\n"),
                    words("Two."),
                    Said::Done
                ],
                "{provider:?}"
            );
            // The next question goes to the same program.
            ask.send(question("And now?")).unwrap();
            assert_eq!(answer(&mut heard).await.last(), Some(&Said::Done));
            drop(ask);
            assert_eq!(heard.next().await, None);
        }
    }

    #[tokio::test]
    async fn an_answer_can_be_stopped_and_the_conversation_goes_on() {
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, setup(Vec::new()));
            // Nothing is under way, so there is nothing to stop.
            ask.send(Ask::Stop).unwrap();
            ask.send(question("A long one")).unwrap();
            assert_eq!(
                heard.next().await,
                Some(Said::Words("It began".to_string()))
            );
            ask.send(Ask::Stop).unwrap();
            assert_eq!(heard.next().await, Some(Said::Stopped), "{provider:?}");
            ask.send(question("A short one")).unwrap();
            assert_eq!(answer(&mut heard).await.last(), Some(&Said::Done));
        }
    }

    #[tokio::test]
    async fn what_goes_wrong_is_said_and_one_can_ask_again() {
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, setup(Vec::new()));
            ask.send(question("At the limit")).unwrap();
            let said = answer(&mut heard).await;
            assert_eq!(said, [Said::Failed("You have hit your limit".to_string())]);
            // The program ends in the middle. The next question starts it anew.
            ask.send(question("Please leave")).unwrap();
            let said = answer(&mut heard).await;
            assert!(
                matches!(&said[..], [Said::Failed(why)] if why.contains("ended before")),
                "{provider:?} {said:?}"
            );
            ask.send(question("Again")).unwrap();
            assert_eq!(answer(&mut heard).await.last(), Some(&Said::Done));
        }
        // One that is not there, and one that may not.
        let root = tempfile::tempdir().unwrap();
        for (provider, says) in [
            (Provider::Codex, "Codex could not be started."),
            (Provider::Antigravity, "cannot answer here yet"),
        ] {
            let tool = Tool::new(provider, "/nowhere/at-all".into(), &app(root.path()), None);
            let (ask, asks) = unbounded_channel();
            let mut heard: Heard = Box::pin(open(tool, setup(Vec::new()), asks));
            ask.send(question("Hello")).unwrap();
            let said = answer(&mut heard).await;
            assert!(
                matches!(&said[..], [Said::Failed(why)] if why.contains(says)),
                "{said:?}"
            );
        }
    }

    /// The next answer, which has to come: a conversation must not hang.
    async fn in_time(heard: &mut Heard, what: &str) -> Vec<Said> {
        tokio::time::timeout(Duration::from_secs(5), answer(heard))
            .await
            .unwrap_or_else(|_| panic!("{what}: nothing comes"))
    }

    #[tokio::test]
    async fn a_program_that_ended_by_itself_starts_again_and_knows_what_was_said() {
        // One ends in place of an answer, one after its answer, and one no
        // longer reads what it is told.
        for (way, answered) in [
            ("Please leave", false),
            ("Say goodbye", true),
            ("Go deaf", true),
        ] {
            for provider in [Provider::Claude, Provider::Codex] {
                let what = format!("{provider:?}, {way}");
                let root = tempfile::tempdir().unwrap();
                let (ask, mut heard) = talk(&root, provider, setup(Vec::new()));
                for words in ["The first?", way] {
                    ask.send(question(words)).unwrap();
                    let _ = in_time(&mut heard, &what).await;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
                std::fs::remove_file(root.path().join("heard")).unwrap();
                ask.send(question("And the second?")).unwrap();
                let said = in_time(&mut heard, &what).await;
                assert_eq!(said.last(), Some(&Said::Done), "{what}");
                let told = std::fs::read_to_string(root.path().join("heard")).unwrap();
                assert!(told.contains("Guest: The first?"), "{what}: {told}");
                assert!(told.contains("You: One."), "{what}: {told}");
                // A question that got no answer is not handed over.
                assert_eq!(told.contains(way), answered, "{what}: {told}");
            }
        }
    }

    #[tokio::test]
    async fn a_program_that_does_not_get_going_can_be_stopped() {
        let root = tempfile::tempdir().unwrap();
        let file = made_up(root.path(), Provider::Codex, "exec sleep 20");
        let tool = Tool::new(Provider::Codex, file, &app(root.path()), None);
        let (ask, asks) = unbounded_channel();
        let mut heard: Heard = Box::pin(open(tool, Setup::default(), asks));
        ask.send(question("Hello")).unwrap();
        ask.send(Ask::Stop).unwrap();
        let said = in_time(&mut heard, "It was told to stop").await;
        assert_eq!(said, [Said::Stopped]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_program_that_does_not_get_going_is_given_up() {
        let root = tempfile::tempdir().unwrap();
        let file = made_up(root.path(), Provider::Codex, "exec sleep 20");
        let tool = Tool::new(Provider::Codex, file, &app(root.path()), None);
        let (ask, asks) = unbounded_channel();
        let mut heard: Heard = Box::pin(open(tool, Setup::default(), asks));
        ask.send(question("Hello")).unwrap();
        let said = answer(&mut heard).await;
        assert!(
            matches!(&said[..], [Said::Failed(why)] if why.contains("took too long to start")),
            "{said:?}"
        );
    }

    #[tokio::test]
    async fn a_question_waits_for_the_answer_under_way() {
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, setup(Vec::new()));
            for words in ["A long one", "A short one"] {
                ask.send(question(words)).unwrap();
            }
            let began = Said::Words("It began".to_string());
            assert_eq!(heard.next().await, Some(began), "{provider:?}");
            ask.send(Ask::Stop).unwrap();
            assert_eq!(heard.next().await, Some(Said::Stopped), "{provider:?}");
            let said = in_time(&mut heard, "The one that waited").await;
            assert_eq!(said.last(), Some(&Said::Done), "{provider:?}");
        }
    }

    #[tokio::test]
    async fn the_program_is_given_the_web_and_the_apps_tools_and_what_was_said_before() {
        let line = |by_person: bool, text: &str| Line {
            by_person,
            text: text.to_string(),
        };
        let earlier = || {
            vec![
                line(true, "How much is in bonds?"),
                line(false, "8 percent."),
            ]
        };
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, setup(earlier()));
            ask.send(question("/and stocks?")).unwrap();
            let _ = answer(&mut heard).await;
            ask.send(question("Thanks")).unwrap();
            let _ = answer(&mut heard).await;
            let told = std::fs::read_to_string(root.path().join("heard")).unwrap();
            // It is handed over once.
            assert_eq!(told.matches("You: 8 percent.").count(), 1, "{told}");
            assert!(told.contains("Guest: How much is in bonds?"), "{told}");
            assert!(told.contains("The guest now writes:"), "{told}");
            assert!(told.contains("/and stocks?"));
        }
        let root = tempfile::tempdir().unwrap();
        let (ask, mut heard) = talk(&root, Provider::Claude, setup(Vec::new()));
        ask.send(question("Hello")).unwrap();
        let _ = answer(&mut heard).await;
        let words = std::fs::read_to_string(root.path().join("words")).unwrap();
        assert!(
            words.contains("--tools WebSearch,WebFetch --allowedTools"),
            "{words}"
        );
        assert!(words.contains("mcp__stocks"));
        for never in ["Bash", "Read", "Write", "dangerously", "bypass"] {
            assert!(!words.contains(never), "{never}");
        }
        // Codex is told in its own way.
        let root = tempfile::tempdir().unwrap();
        let (ask, mut heard) = talk(&root, Provider::Codex, setup(Vec::new()));
        for _ in 0..2 {
            ask.send(question("Hello")).unwrap();
            let _ = answer(&mut heard).await;
        }
        let told = std::fs::read_to_string(root.path().join("heard")).unwrap();
        let start = told.lines().find(|l| l.contains("thread/start")).unwrap();
        let start: Value = serde_json::from_str(start).unwrap();
        let about = &start["params"];
        assert_eq!(about["sandbox"], "read-only");
        assert_eq!(about["approvalPolicy"], "never");
        assert_eq!(about["ephemeral"], true);
        for part in [
            "shell_tool",
            "unified_exec",
            "apps",
            "plugins",
            "multi_agent",
        ] {
            assert_eq!(about["config"]["features"][part], json!(false), "{part}");
        }
        assert_eq!(about["config"]["mcp_servers"]["stocks"]["args"][0], "tools");
        // What it asks for beside is turned down.
        assert!(told.contains("This is not available here."), "{told}");
        // It is told which app it is that asks.
        let first = told.lines().next().unwrap();
        assert!(first.contains(r#""name":"made-up""#), "{first}");
    }

    #[tokio::test]
    async fn the_model_and_the_effort_are_named_to_the_program() {
        let chosen = || Setup {
            model: Some("a-model".to_string()),
            effort: Some("high".to_string()),
            ..Setup::default()
        };
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, chosen());
            ask.send(question("Hello")).unwrap();
            let _ = answer(&mut heard).await;
            let read = |name: &str| std::fs::read_to_string(root.path().join(name)).unwrap();
            if provider == Provider::Claude {
                let words = read("words");
                assert!(words.contains("--model a-model --effort high"), "{words}");
            } else {
                let told = read("heard");
                let line = |of: &str| told.lines().find(|l| l.contains(of)).unwrap().to_string();
                assert!(line("thread/start").contains(r#""model":"a-model""#));
                assert!(line("turn/start").contains(r#""effort":"high""#), "{told}");
            }
        }
    }

    #[tokio::test]
    async fn an_app_without_tools_of_its_own_gives_none() {
        for provider in [Provider::Claude, Provider::Codex] {
            let root = tempfile::tempdir().unwrap();
            let (ask, mut heard) = talk(&root, provider, Setup::default());
            ask.send(question("/hello")).unwrap();
            // A tool that is not the app's is no step of the answer.
            let said = answer(&mut heard).await;
            assert_eq!(said[0], Said::Words("One.".to_string()), "{provider:?}");
            let told = std::fs::read_to_string(root.path().join("heard")).unwrap();
            if provider == Provider::Claude {
                assert!(told.contains("The user writes: /hello"), "{told}");
                let words = std::fs::read_to_string(root.path().join("words")).unwrap();
                assert!(!words.contains("mcp__") && !words.contains("--mcp-config"));
                assert!(words.contains("--strict-mcp-config"), "{words}");
            } else {
                assert!(told.contains(r#""mcp_servers":{}"#), "{told}");
            }
        }
    }

    #[test]
    fn only_the_end_of_a_long_conversation_is_handed_over() {
        let line = |text: String| Line {
            by_person: true,
            text,
        };
        let earlier = [line("a".repeat(EARLIER)), line("the newest".to_string())];
        let said = with_earlier("user", &earlier, "Next?");
        assert!(said.contains("the newest") && said.ends_with("Next?"));
        assert!(said.len() < 1_000);
        assert_eq!(with_earlier("user", &[], "Next?"), "Next?");
    }
}
