"""The interface text that does not go through the translation tables.

    python -I untranslated.py REPO_DIR ZH_DIR [--list]

A string literal is interface text here when it is an argument of a call of a known egui or
workspace drawing function and is not itself the argument of `tr`, `tr_any` or `status`.
Test modules, the Spanish tables and the Chinese table are left out.
"""
import collections
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402

UI_FUNCTIONS = {
    "label", "button", "small_button", "small", "heading", "strong", "weak", "hint",
    "on_hover_text", "on_disabled_hover_text", "selectable_label", "checkbox", "radio_value",
    "toggle_value", "link", "hyperlink_to", "text", "group_title", "pane_title", "section",
    "collapsing", "separator_text", "info_tip", "prop_row", "prop_row_help",
}
# Calls whose string argument is already a key: nothing to report there.
TRANSLATING = {"tr", "tr_any", "status"}
NOT_TEXT = re.compile(r"^[\W\d_]*$")
TEST_MODULE = re.compile(r"^#\[cfg\(test\)]\s*\n\s*(?:pub(?:\([a-z]+\))? )?mod \w+ \{", re.M)
TABLE_HEADS = (
    "fn spanish(", "pub(super) fn spanish(",
    "const STATUS_TEMPLATES: &[(&str, &str)]",
)


def files(repo):
    paths = [p for p in sorted(Path(repo).glob("src/atelier/**/*.rs")) if p.name != "chinese.rs"]
    return paths + [Path(repo) / "src/atelier.rs", Path(repo) / "src/bin/fashioncraft.rs"]


def spans_to_skip(src):
    """Character ranges of the Spanish tables and of the test modules."""
    out = []
    for head in TABLE_HEADS:
        if head in src:
            tokens, lo, hi = tools.body_bounds(src, head)
            out.append((tokens[lo][4], tokens[hi][4]))
    for test in TEST_MODULE.finditer(src):
        tokens = tools.lex(src[test.start():])
        open_k = next(k for k, t in enumerate(tokens) if t[:2] == ("punct", "{"))
        depth = 0
        for k in range(open_k, len(tokens)):
            if tokens[k][:2] == ("punct", "{"):
                depth += 1
            elif tokens[k][:2] == ("punct", "}"):
                depth -= 1
                if depth == 0:
                    out.append((test.start() + tokens[open_k][4], test.start() + tokens[k][4]))
                    break
    return out


def call_of(tokens, k):
    """The function whose argument the token `k` is: back to the parenthesis that opens it."""
    depth = 0
    for j in range(k - 1, max(k - 60, -1), -1):
        kind, text = tokens[j][:2]
        if kind == "punct" and text in ")]":
            depth += 1
        elif kind == "punct" and text in "([":
            if depth == 0:
                return tokens[j - 1][1] if j > 0 and tokens[j - 1][0] == "ident" else None
            depth -= 1
    return None


def main():
    repo, zh_dir = sys.argv[1:3]
    list_all = sys.argv[3:] == ["--list"]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    entries, _, problems = tools.check(repo, tools.extract(repo), zh_dir)
    keyed = {e["key"] for e in entries}
    found = []
    for path in files(repo):
        src = path.read_text(encoding="utf-8")
        skip = spans_to_skip(src)
        tokens = tools.lex(src)
        for k, tok in enumerate(tokens):
            if tok[0] != "str" or len(tok[2]) < 3 or NOT_TEXT.search(tok[2]):
                continue
            if any(lo <= tok[4] <= hi for lo, hi in skip):
                continue
            function = call_of(tokens, k)
            if function in TRANSLATING or function not in UI_FUNCTIONS or tok[2] in keyed:
                continue
            method = k >= 2 and tokens[k - 2][:2] == ("punct", ".") and tokens[k - 3][0] == "ident"
            name = f"{tokens[k - 3][1]}.{function}" if method else function
            found.append((path.name, src.count("\n", 0, tok[4]) + 1, name, tok[2]))
    print(f"{len(found)} interface strings outside the tables, in {len({f[0] for f in found})} files, "
          f"{sum(len(f[3]) for f in found)} characters")
    for name, n in collections.Counter(f[0] for f in found).most_common():
        print(f"  {n:4d} {name}")
    if list_all:
        for f in found:
            print(f"{f[0]}:{f[1]}\t{f[2]}\t{tools.one_line(f[3])[:120]}")


if __name__ == "__main__":
    main()
