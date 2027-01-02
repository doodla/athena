# The explainer site

```
cargo run -p site
```

makes the site from [`studies/`](../studies/), serves it at <http://127.0.0.1:8000> and opens it in a browser. It is not published yet.

- `cargo run -p site -- --phone` also lets other devices in the same network open it, and prints the address for a phone. Use it only in a network you trust.
- `cargo run -p site -- build <directory>` writes it as plain files. They need no server.

## What is on it

- **The journey** (`index.html`): one piece of work from request to done. Its text is [`content/journey.json`](content/journey.json).
- **A page for each study**, its full write-up if it has a README.md, and the list of its claims.
- **A page for each claim**, with the source lines around its quotes and what was seen in the runs.
- **How to read this**: what the marks mean.

Every evidence mark opens a sheet in place. The pages have no script. They are text, styles and what browsers do by themselves, so they are light on a phone.

## Adding a study

Put it into `studies/` and run the checker, as the [main README](../README.md) says. The checker writes `lines.json`, the cited source lines, which the claim pages show. Nothing here needs to change. What helps, and may be left out:

- `"title"` and `"question"` in `intro.json`. Without a title the heading of README.md is used, or else the id.
- A place in the suggested order: `"next"` in `content/journey.json`. Other studies come after those.

If the journey or a study names a claim that does not exist, no site is made, and the error says which.

## How it is made

[`src/data.rs`](src/data.rs) reads, [`src/views/`](src/views/) draws with [Dioxus](https://dioxuslabs.com), a Rust web framework, and [`src/serve.rs`](src/serve.rs) shows. Dioxus was taken over Leptos because its static pages come out as clean HTML with fewer dependencies, and over a plain template library because a later view that needs to react, such as the replay of a run, can use the same components in the browser.

The two style sheets are the only files of the site's own code that are not Rust, because browsers ask for CSS. [`FEEL.md`](FEEL.md) says what they mean and how to change them.
