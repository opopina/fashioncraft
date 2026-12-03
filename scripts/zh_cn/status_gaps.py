"""The status messages the status bar shows in English: set in English, drawn through
`i18n::status`, with no template of their own.

    python -I status_gaps.py REPO_DIR ZH_DIR [--all]

A status assignment is `x.status = "…"` or `x.status = format!("…", …)`. Its message is covered
when the tables have it: the text as it is, or its format string with every placeholder as `{}`,
among the status templates or the extra keys. The rest are listed, file by file.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402
from untranslated import files, spans_to_skip  # noqa: E402


def blank(template):
    return re.sub(r"\{[^{}]*\}", "{}", template.replace("{{", "").replace("}}", ""))


def main():
    repo, zh_dir = sys.argv[1:3]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    entries, zh, _ = tools.check(repo, tools.extract(repo), zh_dir)
    # A message is covered by its own text in any table, or by the form of a format string.
    exact = {e["key"] for e in entries}
    templates = {blank(e["key"]) for e in entries if tools.placeholders(e["key"])}
    found = []
    for path in files(repo):
        if path.name == "chinese.rs":
            continue
        src = path.read_text(encoding="utf-8")
        skip = spans_to_skip(src)
        tokens = tools.lex(src)
        for k, tok in enumerate(tokens):
            if tok[:2] != ("ident", "status") or tokens[k - 1][:2] != ("punct", "."):
                continue
            if tokens[k + 1][:2] != ("punct", "="):
                continue
            if any(lo <= tok[4] <= hi for lo, hi in skip):
                continue
            # The statement's string literals, up to its semicolon at depth 0.
            literals, depth = [], 0
            for j in range(k + 2, min(k + 400, len(tokens))):
                kind, text = tokens[j][:2]
                if kind == "punct" and text in "([{":
                    depth += 1
                elif kind == "punct" and text in ")]}":
                    depth -= 1
                elif kind == "punct" and text == ";" and depth == 0:
                    break
                elif kind == "str" and re.search(r"[A-Za-z]{2,} [A-Za-z{2,}]", tokens[j][2]):
                    literals.append(tokens[j])
            for lit in literals:
                if lit[2] in exact or blank(lit[2]) in templates:
                    continue
                found.append((path.name, lit[3], lit[2]))
    new = sorted({(f, t) for f, _, t in found})
    print(f"{len(found)} status messages without a translation, {len(new)} distinct, "
          f"{sum(len(t) for _, t in new)} characters")
    for f in sorted({f for f, _ in new}):
        print(f"  {sum(1 for g, _ in new if g == f):3d} {f}")
    if sys.argv[3:] == ["--all"]:
        last = None
        for f, t in new:
            if f != last:
                print(f"== {f}")
                last = f
            print(f"  {tools.one_line(t)[:230]}")


if __name__ == "__main__":
    main()
