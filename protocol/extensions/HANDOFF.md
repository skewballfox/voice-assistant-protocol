# Handoff extension

**Name:** `vap/handoff`. **Status:** draft. The messages are in [`handoff.proto`](../proto/vap/handoff/v1alpha1/handoff.proto).

One handler gives a task to another, and can go on when the task is done. For example, a cinema handler books tickets, and then asks a taxi handler for a ride. Without this extension, the person must ask for the taxi separately.

## How it works

1. The second handler lists the tasks that it can do, with `HandoffAbilities` in `DescribeExtension`.
2. The first handler sends a `NeedItem` with the name `vap/handoff`. The bytes are a `Task`.
3. The coordinator chooses a handler for the task. It sends it a normal request, in a new turn of the same conversation. The text is `Task.text`, and the `Task` is a context item with the name `vap/handoff`.
4. The second handler works as always. It can speak, ask questions and get approval.
5. The coordinator sends the first handler an `ItemResult` with a `TaskResult`. The first handler goes on, or ends.

The core needs no change for this. Without the extension, the answer is `SUPPLY_NOT_AVAILABLE`.

## Rules

- **T1.** A handler asks for a task, and not for another handler. The coordinator chooses, and MUST NOT tell either handler who the other one is. So G1 still holds. The coordinator attaches the items itself, and `ContextItem.attached_by` is its own identity.
- **T2.** The user MUST have allowed the first handler to use `vap/handoff`. The coordinator MUST tell the person when another handler takes over.
- **T3.** The first turn waits while the second handler works. Its time limit does not run, and an answer goes to the handler that asked (G16).
- **T4.** If the second handler answers `OUTCOME_NOT_MINE`, the coordinator MAY try another one. If nobody takes the task, the result is `SUPPLY_NOT_AVAILABLE`. After `OUTCOME_FAILED`, it MUST NOT try another one.
- **T5.** With `Task.no_return`, the coordinator answers with `TASK_END_GIVEN` as soon as the second handler has the request. The first handler MUST then end with an empty reply.
- **T6.** The coordinator MUST refuse a task that is inside more than three others. This stops handlers that give a task to each other without end.
- **T7.** An approval is not passed on. The second handler MUST get its own.
- **T8.** Cancelling the first turn also cancels the task. The `TaskResult` then says what really happened, as in H40.
- **T9.** If the first turn is private when the task is given, the coordinator MUST set `Task.private`, and the new turn is private from the start. If the second turn was private, it MUST set `TaskResult.private`, and the first turn is private from then on (H43).
