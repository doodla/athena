# How the site should feel

Like a good sea chart: calm, exact, made to be used. It tells you where the ground is firm and where it is not, and it never decorates. Firstmate already speaks of captains and crews, so the site leaves the sea out of its words and uses only the way a chart draws.

## What each choice means

| On the page | Means | Token |
| --- | --- | --- |
| Buff | People. On a chart it is land | `--land` |
| Pale blue | Machinery: agents, scripts, source lines. On a chart it is shallow water | `--shoal`, `--deep` |
| Magenta | Evidence, and nothing else. Charts print in magenta what is laid over the map | `--evidence` |
| Solid line, upright label | Held by code | `--fixed` |
| Dotted line, leaning label | Asked for in words. Charts set what floats in italics | `--afloat` |
| Dashed line | Partly held by code | |

A meaning is never carried by color alone. There is always a word, a shape or a place as well.

## Rules of thumb

- The phone is drawn first. What does not fit gets another form there: lanes become narrow, and rows of a table become cards.
- One line of work runs down the page. Steps are not boxed.
- Motion shows arrival and nothing more. A reader who asked for less motion gets none.
- Light and dark follow the reader's system.
- Text says things plainly. No jokes, and no praise.

## Changing it

1. Change the meaning here first, if it changes.
2. Change the values in [`style/tokens.css`](style/tokens.css). Each color has a light and a dark value in one place. Sizes, type and pace are there too.
3. Touch [`style/site.css`](style/site.css) only when the form changes and not just the look. It holds no colors of its own, except a shadow.
4. Look at the journey, a study, a claim and a write-up, on a phone and a wide screen, light and dark. Text needs a contrast of at least 4.5 to 1.
