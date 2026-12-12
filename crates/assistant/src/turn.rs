use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Map, Value};
use tokio::time::{Instant, timeout_at};

use crate::answer::{content, refusal, summary};
use crate::context::Context;
use crate::{
    ChatMessage, ChatRequest, Journal, Model, ModelError, Outcome, Prior, Reply, Step, StepOutcome,
    ToolCall, ToolChoice, Toolbox,
};

/// How far one turn may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Tool calls run in one turn; the request after the last must answer.
    pub max_tool_calls: u32,
    /// Characters one request's messages carry in all.
    pub max_input_chars: usize,
    /// The whole turn: every request and call in it.
    pub turn_timeout: Duration,
}

/// What one turn starts from.
#[derive(Debug, Clone, Copy)]
pub struct TurnInput<'a> {
    /// The system message (`system_prompt`).
    pub system: &'a str,
    pub prior: &'a [Prior],
    pub asked: &'a str,
}

/// How a turn ended and the words the person is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEnd {
    pub outcome: Outcome,
    pub text: String,
    /// Tool calls that ran.
    pub tool_calls: u32,
}

fn ended(outcome: Outcome, text: &str, tool_calls: u32) -> TurnEnd {
    TurnEnd {
        outcome,
        text: text.to_owned(),
        tool_calls,
    }
}

const OUT_OF_TIME: &str = "This turn ran out of time before an answer. The steps above were taken.";
const NO_ANSWER: &str = "The model did not answer. Try again in a moment.";
const UNUSABLE: &str = "The model's reply could not be used. Try again, or ask for less at once.";
const AT_LIMIT: &str = "I reached the most tool calls one turn may make. Ask again to go on.";

/// Runs one turn: asks the model, runs the tools it calls as the toolbox allows, and repeats
/// until it answers or a limit ends the turn. Each step goes to the journal as it ends.
pub async fn run_turn(
    model: &dyn Model,
    toolbox: &dyn Toolbox,
    journal: &dyn Journal,
    input: TurnInput<'_>,
    limits: Limits,
) -> TurnEnd {
    let deadline = Instant::now() + limits.turn_timeout;
    let mut context = Context::new(
        input.system.to_owned(),
        input.prior,
        input.asked,
        limits.max_input_chars,
    );
    let mut calls = Calls::new(limits);
    loop {
        let choice = if calls.ran >= limits.max_tool_calls {
            ToolChoice::None
        } else {
            ToolChoice::Auto
        };
        let messages = context.messages();
        let request = ChatRequest {
            messages: &messages,
            tools: toolbox.tools(),
            choice,
        };
        let waiting = async {
            if journal.is_streaming() {
                model.stream(request, journal).await
            } else {
                model.chat(request).await
            }
        };
        let received = tokio::select! {
            biased;
            _ = journal.stopped() => return ended(Outcome::Stopped,"Stopped",calls.ran),
            answer = timeout_at(deadline,waiting) => answer,
        };
        let reply = match received {
            Err(_) => return ended(Outcome::Timeout, OUT_OF_TIME, calls.ran),
            Ok(Err(ModelError::Unavailable(error))) => {
                tracing::warn!(%error, "the assistant's model did not answer");
                return ended(Outcome::ModelUnavailable, NO_ANSWER, calls.ran);
            }
            Ok(Err(ModelError::Unusable(error))) => {
                tracing::warn!(%error, "the assistant's model replied with nothing usable");
                return ended(Outcome::ModelUnusable, UNUSABLE, calls.ran);
            }
            Ok(Ok(reply)) => reply,
        };
        if reply.calls.is_empty() || choice == ToolChoice::None {
            return answer(reply, choice, calls.ran);
        }
        context.push(ChatMessage::Assistant {
            text: reply.text.clone(),
            calls: reply.calls.clone(),
        });
        for call in &reply.calls {
            if journal.is_stopped() {
                return ended(Outcome::Stopped, "Stopped", calls.ran);
            }
            let (step, said) = match timeout_at(deadline, calls.run(toolbox, call)).await {
                Ok(ran) => ran,
                Err(_) => return ended(Outcome::Timeout, OUT_OF_TIME, calls.ran),
            };
            journal.step(&step).await;
            context.push(ChatMessage::Tool {
                call_id: call.id.clone(),
                content: said,
            });
        }
    }
}

// The model's last word: its text, or the turn's own words when it gave none.
fn answer(reply: Reply, choice: ToolChoice, ran: u32) -> TurnEnd {
    let at_limit = choice == ToolChoice::None;
    let cut = reply.finish == crate::Finish::Length;
    match reply.text {
        Some(text) if cut => TurnEnd {
            outcome: Outcome::Cut,
            text,
            tool_calls: ran,
        },
        Some(text) => TurnEnd {
            outcome: if at_limit {
                Outcome::ToolLimit
            } else {
                Outcome::Answered
            },
            text,
            tool_calls: ran,
        },
        None if at_limit => ended(Outcome::ToolLimit, AT_LIMIT, ran),
        None => ended(Outcome::ModelUnusable, UNUSABLE, ran),
    }
}

/// The calls of one turn: what ran, and what was asked before, so a call repeated with the
/// same arguments is answered without running again.
struct Calls {
    limits: Limits,
    ran: u32,
    seen: HashSet<String>,
}

impl Calls {
    fn new(limits: Limits) -> Self {
        Self {
            limits,
            ran: 0,
            seen: HashSet::new(),
        }
    }

    /// One call: judged, run when it may be, and answered with the step and the text the
    /// model is sent.
    async fn run(&mut self, toolbox: &dyn Toolbox, call: &ToolCall) -> (Step, String) {
        let parsed = arguments(&call.arguments);
        let shown = parsed
            .clone()
            .map_or_else(|| Value::String(call.arguments.clone()), Value::Object);
        let step = |outcome, summary: &str| Step {
            tool: call.name.clone(),
            arguments: shown.clone(),
            outcome,
            summary: summary.to_owned(),
            proposal_id: None,
        };
        if self.ran >= self.limits.max_tool_calls {
            let words = "No more tool calls this turn: answer with what you have.";
            return (step(StepOutcome::Limit, words), refusal("limit", words));
        }
        // Every call counts, run or not: a model that keeps asking wrongly still ends.
        self.ran += 1;
        let Some(spec) = toolbox.tools().iter().find(|tool| tool.name == call.name) else {
            let words = "There is no such tool here. Use only the tools you were given.";
            return (
                step(StepOutcome::Unknown, words),
                refusal("unknown-tool", words),
            );
        };
        let Some(parsed) = parsed else {
            let words = "The arguments were not a JSON object. Call again with an object.";
            return (step(StepOutcome::Refused, words), refusal("invalid", words));
        };
        let key = format!("{}{}", call.name, Value::Object(parsed.clone()));
        if !self.seen.insert(key) {
            let words = "This call was made already in this turn: use its answer above.";
            return (
                step(StepOutcome::Repeated, words),
                refusal("repeated", words),
            );
        }
        let answer = toolbox.call(&call.name, Value::Object(parsed)).await;
        let room = self.limits.max_input_chars / 4;
        let Some(said) = content(&answer, room) else {
            let words = "The answer is too long for this conversation. Ask for fewer rows, a \
                         narrower range of dates or one account.";
            return (
                step(StepOutcome::Refused, words),
                refusal("too-large", words),
            );
        };
        let (outcome, line, proposal_id) = summary(spec.class, &answer);
        let mut step = step(outcome, &line);
        step.proposal_id = proposal_id;
        (step, said)
    }
}

// Arguments as an object; an empty string is the empty object some models send.
fn arguments(text: &str) -> Option<Map<String, Value>> {
    if text.trim().is_empty() {
        return Some(Map::new());
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}
