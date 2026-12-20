# logic: notes for agents

README.md says what the catalog, the command line and Logic Atlas (the site in `docs/`) are, and
how to regenerate `docs/catalog.json`.

## Backlog

What's next is tracked in `BACKLOG.md` at the repo root. It's shown as it stands on the
default branch, so it has to be true there.

- Sections: a `# Backlog` title, then `## Now` (one ordered list, in order), `## Later`,
  `## Done`. Later may be grouped under `###` headings; Now may not. Every item under Now
  is numbered `1.`, so that adding or removing one doesn't renumber the rest.
- An item is one list item of a line or two, and something that can be finished. If it needs
  more, it links to a details file as a plain Markdown link
  (`1. [Jump and fast fall](backlog/jump.md)`), deleted when the item is done. A details
  file starts with a link back, `[← Backlog](../BACKLOG.md)`, above its title. A standing
  practice (read the feedback first, audit the data) isn't an item: it goes in the repo's
  `CLAUDE.md`.
- An item that can't start before a date starts with it: "From 17 Dec: …". An item only the
  owner can do (a decision, a key, a setting on their account) starts with "Owner:".
- An item for the strongest model, as it's long, hard or read by others (a design, a book),
  starts with "Deep:"; a routine one (a pin bump, a rename), with "Light:". The rest take the
  default. A date goes first: "From 3 Jan: Deep: …". Which model and effort each means is
  agents' to say, in one place: no backlog names a model.
- Keep it current: move what you finished to Done in the same change, and put new ideas
  under Later instead of leaving them in the chat. Don't invent items.
- Done is newest first, a line each. It keeps about the last ten; git has the rest. A line
  needs no number for the pull request it goes in with (`git blame` finds that one), so don't
  guess it; name others that exist already, like another repo's (`(forge#59)`).
- Name an item by its words or its details file, not by its number: numbers shift when an
  item above it is done. Told a number, say the item's title back before you start.
- On "go", read `BACKLOG.md` and continue with the first item under Now that you can do:
  not the owner's, and not one still waiting for its date. Tell the owner which of theirs
  are waiting.

## Decisions

- Logic Atlas plots what's known (2026-12-20). An entry's fewest-calls circuit joins its frontier
  wherever nothing there beats it. A construction it beats stays on the plot as a marker of its
  own, off the frontier line, named for what it's for: the carry lookaheads' is "Carry-in through
  two gates". The constructions stay in the command line and the README.
