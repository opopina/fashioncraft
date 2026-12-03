"""Every string literal of the interface code outside the translation tables, and how it is used.

    python -I inventory.py REPO_DIR ZH_DIR OUT_TSV [--all]

One line per literal outside the test modules and the Spanish tables: file, line, use, text.
`use` is what the literal sits in: the function, method or macro whose argument it is (`ui.label`,
`RichText::new`, `format!`), `tr` when it is the argument of a translating call, or `arm`,
`const`, `array`, `struct` for the others. Without `--all`, the lines that are already in the
tables are left out.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402
from untranslated import NOT_TEXT, files, spans_to_skip  # noqa: E402

TRANSLATING = {"tr", "tr_any", "status"}


def call_of(tokens, k):
    """(use, is_argument): the call the token `k` is an argument of, else what encloses it."""
    depth = 0
    for j in range(k - 1, -1, -1):
        kind, text = tokens[j][:2]
        if kind == "punct" and text in ")]}":
            depth += 1
        elif kind == "punct" and text in "([{":
            if depth:
                depth -= 1
                continue
            before = tokens[j - 1][:2] if j > 0 else (None, None)
            if before == ("punct", "!"):
                # A macro: the name before the bang, with its path.
                parts = []
                m = j - 2
                while m >= 0 and (tokens[m][0] == "ident" or tokens[m][:2] == ("punct", "::")):
                    parts.append(tokens[m][1])
                    m -= 1
                return "".join(reversed(parts)).lstrip(":") + "!", True
            if before[0] != "ident":
                return {"(": "paren", "[": "array", "{": "braces"}[text], False
            # A path such as RichText::new, or a method after a dot, or a bare name.
            parts = [before[1]]
            m = j - 2
            if m >= 0 and tokens[m][:2] == ("punct", "::"):
                while m >= 0 and (tokens[m][0] == "ident" or tokens[m][:2] == ("punct", "::")):
                    parts.append(tokens[m][1])
                    m -= 1
                return "".join(reversed(parts)), True
            if m >= 0 and tokens[m][:2] == ("punct", ".") and tokens[m - 1][0] == "ident":
                parts.append(".")
                parts.append(tokens[m - 1][1])
            return "".join(reversed(parts)), True
        elif kind == "punct" and text in ("=>", "=", ";"):
            # A comma only separates arguments of the same call: look past it.
            if depth == 0:
                return {"=>": "arm", "=": "const", ";": "bare"}[text], False
    return "bare", False


def main():
    repo, zh_dir, out = sys.argv[1:4]
    keep_all = sys.argv[4:] == ["--all"]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    entries, _, _ = tools.check(repo, tools.extract(repo), zh_dir)
    keyed = {e["key"] for e in entries}
    rows = []
    for path in files(repo):
        src = path.read_text(encoding="utf-8")
        skip = spans_to_skip(src)
        tokens = tools.lex(src)
        for k, tok in enumerate(tokens):
            # Words, not marks: three characters or more, a letter in them.
            if tok[0] != "str" or len(tok[2]) < 3 or NOT_TEXT.search(tok[2]):
                continue
            if any(lo <= tok[4] <= hi for lo, hi in skip):
                continue
            use, is_argument = call_of(tokens, k)
            if is_argument and use.rsplit("::", 1)[-1].rsplit(".", 1)[-1] in TRANSLATING:
                use = "tr"
            if use == "tr" or (tok[2] in keyed and not keep_all):
                continue
            rows.append((path.name, tok[3], use, tools.one_line(tok[2])))
    Path(out).write_text(
        "".join(f"{f}\t{n}\t{u}\t{t}\n" for f, n, u, t in rows), encoding="utf-8", newline="\n")
    print(f"{len(rows)} literals outside the tables in {len({r[0] for r in rows})} files, "
          f"{sum(len(r[3]) for r in rows)} characters -> {out}")


if __name__ == "__main__":
    main()
