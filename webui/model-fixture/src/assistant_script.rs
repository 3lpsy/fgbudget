//! What the pretend assistant says: a fixed script over the household, so every journey and
//! screenshot sees the same turn. It reads through the state as the tools would.

use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    AssistantMessage, AssistantRole, Conversation, ProposalAction, ProposalInput, ProposalOrigin,
    StepOutcome, ToolStep, TurnOutcome,
};

/// One conversation of the pretend server, with the budget it is about.
pub(super) struct Chat {
    pub budget_id: String,
    pub conversation: Conversation,
    pub messages: Vec<AssistantMessage>,
}

/// Builds one turn's messages, numbering them from `next_id`.
pub(super) struct Script {
    pub turn: u32,
    pub next_id: i64,
    pub messages: Vec<AssistantMessage>,
}

impl Script {
    pub fn new(turn: u32, next_id: i64) -> Self {
        Self {
            turn,
            next_id,
            messages: Vec::new(),
        }
    }

    fn push(&mut self, role: AssistantRole, text: Option<String>, step: Option<ToolStep>) {
        self.next_id += 1;
        let ended = (role == AssistantRole::Assistant).then_some(TurnOutcome::Answered);
        self.messages.push(AssistantMessage {
            id: self.next_id,
            turn: self.turn,
            role,
            text,
            step,
            ended,
            created_at: clock().now,
        });
    }

    pub fn said(&mut self, role: AssistantRole, text: &str) {
        self.push(role, Some(text.to_owned()), None);
    }

    pub fn step(&mut self, name: &str, arguments: &str, summary: &str, proposal: Option<String>) {
        let step = ToolStep {
            name: name.to_owned(),
            arguments: arguments.to_owned(),
            outcome: StepOutcome::Done,
            summary: summary.to_owned(),
            proposal_id: proposal,
        };
        self.push(AssistantRole::Tool, None, Some(step));
    }
}

fn money(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let (whole, cents) = (minor.unsigned_abs() / 100, minor.unsigned_abs() % 100);
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}${grouped}.{cents:02}")
}

/// The answer to a question about money: the accounts, read.
pub(super) fn accounts(script: &mut Script, state: &State) {
    let open: Vec<_> = state.accounts.iter().filter(|row| !row.closed).collect();
    let summary = format!("{} accounts", open.len());
    script.step("list_accounts", "{}", &summary, None);
    let largest = open
        .iter()
        .map(|row| state.account(row))
        .max_by_key(|row| row.balance);
    let text = match largest {
        Some(account) => format!(
            "You have {} open accounts. The largest is {}, at {}.",
            open.len(),
            account.name,
            money(account.balance)
        ),
        None => "This budget has no open account yet.".to_owned(),
    };
    script.said(AssistantRole::Assistant, &text);
}

const PROPOSED: &str = "I proposed a new category, Pet care, under Everyday. Nothing changes until \
you approve it.";
const READ_ONLY: &str = "This chat can only read, so I cannot suggest it here. You can add the \
category on the Categories page.";

/// The answer to a request for a change: a proposal filed, when this chat may propose.
pub(super) fn propose(
    script: &mut Script,
    state: &mut State,
    by: &str,
    chat_id: &str,
    can_propose: bool,
) -> Outcome {
    let groups = state.groups.len();
    script.step("list_categories", "{}", &format!("{groups} groups"), None);
    if !can_propose {
        script.said(AssistantRole::Assistant, READ_ONLY);
        return Ok(());
    }
    let action = ProposalAction::CreateCategory {
        group_id: "group-everyday".to_owned(),
        name: "Pet care".to_owned(),
    };
    let input = ProposalInput {
        action,
        note: "The vet visits have no category of their own.".to_owned(),
    };
    let proposal = state.propose(input, by)?;
    if let Some(stored) = state.proposals.first_mut() {
        stored.proposal.origin = ProposalOrigin::Assistant;
        stored.proposal.origin_ref = Some(chat_id.to_owned());
    }
    let arguments = r#"{"group_id":"group-everyday","name":"Pet care"}"#;
    let summary = proposal.preview.summary.clone();
    script.step(
        "propose_create_category",
        arguments,
        &summary,
        Some(proposal.id),
    );
    script.said(AssistantRole::Assistant, PROPOSED);
    Ok(())
}

/// The conversation the household already had: a look at last month.
pub(super) fn earlier(budget_id: &str) -> Chat {
    let mut script = Script::new(1, 0);
    script.said(AssistantRole::Person, "Where did the money go in October?");
    script.step("get_month", r#"{"month":"2026-10"}"#, "1 month", None);
    let search = r#"{"from":"2026-10-01","to":"2026-10-31","size":25}"#;
    script.step(
        "search_transactions",
        search,
        "25 transactions, more follow",
        None,
    );
    let answer = "October's spending was mostly Housing and Groceries. Dining came in over what \
it was given, by $42.50.";
    script.said(AssistantRole::Assistant, answer);
    let at = clock().now - 2 * 86_400;
    for message in &mut script.messages {
        message.created_at = at;
    }
    Chat {
        budget_id: budget_id.to_owned(),
        conversation: Conversation {
            id: "chat-41".to_owned(),
            title: "Where did the money go in October?".to_owned(),
            turns: 1,
            created_at: at,
            updated_at: at,
        },
        messages: script.messages,
    }
}
