use fgbudget_webui_model::{
    AssistantMessage, AssistantRole, Conversation, ConversationDetail, StepOutcome, ToolStep, Turn,
    TurnOutcome,
};

use crate::words::{Block, blocks, checked, merged, meta_line, room_line, steps_line};

fn step(name: &str, proposal: Option<&str>) -> ToolStep {
    ToolStep {
        name: name.to_owned(),
        arguments: "{}".to_owned(),
        outcome: StepOutcome::Done,
        summary: "2 accounts".to_owned(),
        proposal_id: proposal.map(str::to_owned),
    }
}

fn message(id: i64, role: AssistantRole, step: Option<ToolStep>) -> AssistantMessage {
    AssistantMessage {
        id,
        turn: 1,
        role,
        text: step.is_none().then(|| format!("message {id}")),
        step,
        ended: (role == AssistantRole::Assistant).then_some(TurnOutcome::Answered),
        created_at: 0,
    }
}

fn conversation(id: &str) -> Conversation {
    Conversation {
        id: id.to_owned(),
        title: "Balances".to_owned(),
        turns: 1,
        created_at: 0,
        updated_at: 0,
    }
}

#[test]
fn a_run_of_steps_folds_into_one_block_between_the_words() {
    let messages = [
        message(1, AssistantRole::Person, None),
        message(2, AssistantRole::Tool, Some(step("list_accounts", None))),
        message(3, AssistantRole::Tool, Some(step("list_accounts", None))),
        message(
            4,
            AssistantRole::Tool,
            Some(step("propose_set_category", Some("p-1"))),
        ),
        message(5, AssistantRole::Assistant, None),
    ];
    let shown = blocks(&messages);
    assert_eq!(shown.len(), 3);
    let Block::Steps { key, steps } = &shown[1] else {
        panic!("the steps sit between the question and the answer: {shown:?}");
    };
    assert_eq!((*key, steps.len()), (2, 3));
    assert_eq!(
        steps_line(steps),
        "3 tool calls: list_accounts, propose_set_category"
    );
    assert_eq!(steps_line(&steps[..1]), "1 tool call: list_accounts");
}

#[test]
fn the_thread_is_the_read_then_what_the_last_turn_added() {
    let read = ConversationDetail {
        conversation: conversation("chat-1"),
        messages: vec![
            message(1, AssistantRole::Person, None),
            message(2, AssistantRole::Assistant, None),
        ],
    };
    let turn = Turn {
        conversation: conversation("chat-1"),
        outcome: TurnOutcome::Answered,
        messages: vec![
            message(3, AssistantRole::Person, None),
            message(4, AssistantRole::Assistant, None),
        ],
    };
    let ids = |messages: Vec<AssistantMessage>| messages.iter().map(|it| it.id).collect::<Vec<_>>();
    assert_eq!(
        ids(merged(Some(&read), Some(&turn), "chat-1")),
        [1, 2, 3, 4]
    );
    assert_eq!(
        ids(merged(None, Some(&turn), "chat-1")),
        [3, 4],
        "before the read lands"
    );
    let mut caught_up = read.clone();
    caught_up.messages.extend(turn.messages.clone());
    assert_eq!(
        ids(merged(Some(&caught_up), Some(&turn), "chat-1")),
        [1, 2, 3, 4]
    );
    assert!(
        merged(Some(&read), Some(&turn), "chat-2").is_empty(),
        "another conversation's"
    );
}

#[test]
fn a_draft_is_trimmed_and_held_to_the_limit() {
    assert_eq!(checked("  Balances?\n", 100), Ok("Balances?".to_owned()));
    assert!(checked(" \n ", 100).is_err());
    let long = "é".repeat(101);
    assert_eq!(
        checked(&long, 100),
        Err("A message is at most 100 characters; this one has 101".to_owned())
    );
    assert_eq!(room_line(&"a".repeat(79), 100), None);
    assert_eq!(
        room_line(&"a".repeat(80), 100).as_deref(),
        Some("80 of 100")
    );
    assert_eq!(meta_line(1, "just now"), "1 turn, just now");
    assert_eq!(meta_line(3, "2 days ago"), "3 turns, 2 days ago");
}
