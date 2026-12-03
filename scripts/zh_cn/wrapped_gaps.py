"""The texts the code asks the tables for that the tables do not have: an English text drawn
in English in every language.

    python -I wrapped_gaps.py REPO_DIR ZH_DIR [--all]

Looked for: a string literal given to `tr(…)` or `tr_ui(…)`, and the format string of a
`trf!`, outside the test modules and the tables. A literal is covered when the tables have it
as it is, or have it as a template (every placeholder as `{}`).
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402
from status_gaps import blank  # noqa: E402
from untranslated import files, spans_to_skip  # noqa: E402


def main():
    repo, zh_dir = sys.argv[1:3]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    entries, zh, _ = tools.check(repo, tools.extract(repo), zh_dir)
    exact = {e["key"] for e in entries}
    templates = {blank(e["key"]) for e in entries if tools.placeholders(e["key"])}
    found = []
    for path in files(repo):
        if path.name in ("chinese.rs", "i18n.rs"):
            continue
        src = path.read_text(encoding="utf-8")
        skip = spans_to_skip(src)
        tokens = tools.lex(src)
        for k, tok in enumerate(tokens):
            if tok[0] != "str":
                continue
            # `tr(…, "text")`, `tr_any(…, "text")`, `tr_ui("text")`: the call before the literal.
            call = None
            for j in range(k - 1, max(k - 12, -1), -1):
                if tokens[j][:2] == ("punct", "("):
                    name = tokens[j - 1][1] if j >= 1 and tokens[j - 1][0] == "ident" else None
                    bang = j >= 2 and tokens[j - 2][:2] == ("punct", "!")
                    call = (name or "") + ("!" if bang else "")
                    break
            if call not in ("tr", "tr_any", "tr_ui", "trf!"):
                continue
            if any(lo <= tok[4] <= hi for lo, hi in skip):
                continue
            if tok[2] in exact or blank(tok[2]) in templates:
                continue
            found.append((path.name, tok[3], call, tok[2]))
    distinct = {(f, t) for f, _, _, t in found}
    print(f"{len(found)} texts asked of the tables that they lack, {len(distinct)} distinct, "
          f"{sum(len(t) for _, t in distinct)} characters")
    for f in sorted({f for f, _ in distinct}):
        print(f"  {sum(1 for g, _ in distinct if g == f):3d} {f}")
    if sys.argv[3:] == ["--all"]:
        last = None
        for f, n, call, t in found:
            if f != last:
                print(f"== {f}")
                last = f
            print(f"  {n:5d} {call:6.6s} {tools.one_line(t)[:200]}")


if __name__ == "__main__":
    main()
