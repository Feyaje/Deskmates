# Mudget Studio

Point a Mudget Studio webhook (or any kanban/CI tool) at:

```
POST http://127.0.0.1:47321/hook/mudget
```

Payload:

```json
{
  "event": "task.done",
  "project": "Deskmates",
  "task": { "number": 4, "title": "Login screen", "url": "https://studio.mudget.tech/..." }
}
```

| `event`                         | Pet state | Bubble                   |
|---------------------------------|-----------|--------------------------|
| `task.done`, `task.completed`   | happy     | Task done: #4 Login…     |
| `task.review`                   | waiting   | Ready for review: …      |
| `task.started`, `task.moved`    | working   | Moved: …                 |
| `task.created`                  | idle      | New task: …              |
| `task.user`, `task.assigned_to_me` | waiting | Your turn: …            |
| `bug.created`                   | error     | New bug: …               |

Clicking the bubble opens `task.url`.

Because the pet only listens on `127.0.0.1`, the webhook must be sent from the
same computer (for example by a small local relay that polls your board), or
call the generic endpoint from your own script:

```bash
deskmate say "Card #4 is done" --state happy --url https://studio.mudget.tech/...
```
