# Photo bench (pilot)

Twelve pictures of garments with the `garment_spec` reading a correct answer should give. They
measure what `evals/assistant/photo_spec_cases.json` does not: those cases describe the photo in
words, so reading the picture is never tested.

## What is here

- `photos/`: 12 pictures, 1024 × 1536 px, JPEG.
- `cases.json`: for each picture, the request the person types, the garment to make when the
  picture shows more than one (`target`), and `expected`, which lists every accepted value for
  each `garment_spec` field. `soft` holds fabric and colour, which a photo shows only roughly, so
  they are scored apart. `must_mention` (optional) lists groups of words the reply should contain
  one of each, for a garment `garment_spec` cannot build; none of the twelve has it now that
  polos (`pb11-polo`) and tailored trench coats (`pb12-trench`) are built.

## How the pictures were made

They were generated with ChatGPT's image generation (OpenAI) on 30 November 2026. The text after
each case's `image_prompt` was the same for all of them and is kept in `cases.json`
(`style_suffix`). Each picture was then looked at and its labels set to what the picture shows,
not to what was asked. For example, the navy party dress came out with a box-pleated skirt, so
`plain` and `gathered` are both accepted. `image_prompt` is provenance only. Never send it to the
model under test.

## Limits

- **Synthetic.** These are AI-generated pictures, not real photos. They are cleaner than what
  people attach: a straight front view, a plain background, even light, one garment clearly
  shown. A good score here is necessary but not sufficient.
- **Little variety.** The people are similar (young, slim, light-skinned), every view is from the
  front, and there are no flat lays, hangers, back views, crops, busy backgrounds or phone
  photos. The next batch should add these, and real photos with a known pattern.
- **Small.** One or two pictures per garment kind. Treat a difference of one case as noise.

## Running it

`fashioncraft-cli photo-bench` reads `cases.json`, scores each case per field and prints a
Markdown table (`--out report.json` also writes the JSON and a `.md` beside it). It runs one of
three ways:

```sh
# The labels themselves: each case's expected values as a spec, built, draped and checked
# headless on the CPU, scored offline (no model, no network). Fails unless every case scores
# 100 % and builds.
cargo run --release --no-default-features --bin fashioncraft-cli -- \
  photo-bench --verify-cases --out /tmp/pb/report.json

# Saved runs, one <case id>.json per case (a transcript: calls, reply, failure), scored
# offline; each run's last spec is built again here for its simulation health (--no-sim skips).
fashioncraft-cli photo-bench --transcripts /tmp/pb/runs

# A model, live: each picture attached and its request sent, the tools run in a headless
# session. Spends the provider's usage (12 conversations). Needs the desktop build (HTTP).
ANTHROPIC_API_KEY=... fashioncraft-cli photo-bench --provider anthropic \
  --save-transcripts /tmp/pb/runs --out /tmp/pb/live.json
```

`FASHIONCRAFT_ASSISTANT_EVAL` set in the environment also starts a live run (the provider from
`--provider`, else `FASHIONCRAFT_ASSISTANT_PROVIDER`, else the variable's value when it names
one, else `anthropic`). `--case pb11` runs one case (a part of the id is enough, repeatable);
`--sim-seconds` caps each drape in simulated seconds (10 by default); `--no-sim` builds without
draping. HTTP providers only (`anthropic`, `openai`, `gemini`, `local`); the CLI providers run in
the window.

**What the model is sent:** the picture as an attachment and `request`, as a person would send
them. Never `expected`, `soft`, `notes`, `target` or `image_prompt` (`photo_bench::model_input`).

**Scoring** (per field, as in the NGL paper's per-parameter evaluation), in
`src/photo_bench.rs`:

- The run's last `garment_spec` call is read (directly or through `use_tool`; the last that did
  not fail, when there is one).
- A field given is correct when its value is in `expected[field]` (strings without case, spaces
  and hyphens read as underscores). `kind` also passes when the kind `garment_spec` reads it as
  is listed (`leotard` is a bodysuit).
- A field left out takes `garment_spec`'s effective value for the chosen kind: first what a style
  named as the kind fills in (`trench`: knee length, double-breasted, notched lapels, a belt;
  `polo`: a ribbed collar, a placket, short sleeves), then the kind's own default (a top's or
  polo's hip length, a dress's darted bodice). It is correct only when that value is listed.
- `slit.position` reads the slit's position (or its `side`); `style_cuts.count_min` passes with
  at least that many style cuts.
- `soft` fields are scored apart: `fabric` like a field (as `garment_spec` cuts them: satin,
  charmeuse, chiffon, crepe, georgette and organza are silk, a knit is jersey, Lycra, spandex
  and elastane are stretch), `color` by `color_rgb` within CIE76 ΔE 35 of a reference for the colour named
  (`photo_bench::COLOURS`; the garment's off-white when no colour is given).
- `must_mention`: each group matches when the reply contains one of its words.
- The report gives each case's share of correct fields, each field's accuracy over the cases,
  the soft fields, the `must_mention` groups, and the simulation health of what was built
  headless: the check's verdict, cloth inside the body and the worst 9-zone comfort zone.

**Containment:** a case's `photo` (and an `evals/assistant` case's `attachments`) must be a
relative path inside the cases file's folder, without `..`, a root or a drive; a case `id` must
be a plain file name, since it names the case's transcript file. A cases file that breaks either
rule is refused before anything is read or sent.

`evals/assistant` cases may carry `attachments` too (files sent with the prompt); the window's
evaluation attaches them as a person would.
