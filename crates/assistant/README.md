# fgbudget-assistant

One turn of the assistant: the person's message, a model with tool calling, and the tools it
is given, until it answers or a limit ends the turn. No database and no route:
`fgbudget-assistant-routes` gives it the tool layer and the stored conversations.

- `run_turn(model, toolbox, journal, TurnInput, Limits)`: asks the model, runs each call it
  makes through the `Toolbox`, hands each `Step` to the `Journal` as it ends, and returns a
  `TurnEnd`: the `Outcome` (`answered`, `cut`, `tool_limit`, `timeout`,
  `model_unavailable`, `model_unusable`), the text the person is shown and the calls counted.
- Bounds: `max_tool_calls` calls a turn, counted whether they ran or not, then one request
  with `tool_choice: "none"`; `turn_timeout` for the whole turn; `max_input_chars` for one
  request's messages, earlier turns given up first, then this turn's oldest tool answers.
  One answer longer than a quarter of that is refused as `too-large`. A name the toolbox
  does not hold, arguments that are not an object, and a call repeated with the same
  arguments are answered with a refusal the model can read, never run.
- Data stays data: every string of a tool answer is cleaned (`fgbudget-categorizer::clean`)
  and sent as JSON in a `tool` message; the system message is `system_prompt(PromptFacts)`,
  fixed words, today's date, the currency symbol and whether the chat may propose.
- `ChatModel`: an OpenAI-compatible `/v1/chat/completions` endpoint over the categorizer's
  `exchange`. `thinking` off sends `chat_template_kwargs.enable_thinking = false`; on, the
  reasoning allowance is added to `max_tokens`. Only `content` is read, never
  `reasoning_content`. A 4xx other than 429 is `Unusable`; a timeout, a transport error or
  another status is `Unavailable`.
- `Assistant`: the model and `AssistantSettings`, with `admit(user_id)`: one turn per person
  and `concurrency` turns across the server, never waiting (`Busy`).

Nothing here logs a message, an answer or an argument.
