"""Every `trf!` of the interface code, and the ones whose message may not fit their template.

    python -I trf_scan.py REPO_DIR [--all]

A message does not fit its template when two placeholders stand next to each other, or when a
value is a conditional that may be the empty string: the matching leaves the message in English.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402
from untranslated import files, spans_to_skip  # noqa: E402


def main():
    repo = sys.argv[1]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    rows = []
    for path in files(repo):
        if path.name in ("chinese.rs", "i18n.rs"):
            continue
        src = path.read_text(encoding="utf-8")
        skip = spans_to_skip(src)
        tokens = tools.lex(src)
        for k, tok in enumerate(tokens):
            if tok[:2] != ("ident", "trf") or tokens[k + 1][:2] != ("punct", "!") \
                    or tokens[k + 2][:2] != ("punct", "(") or tokens[k + 3][0] != "str":
                continue
            if any(lo <= tok[4] <= hi for lo, hi in skip):
                continue
            depth, j = 1, k + 3
            while depth:
                depth += {"(": 1, ")": -1}.get(tokens[j][1] if tokens[j][0] == "punct" else "", 0)
                j += 1
            args = tokens[k + 4:j - 1]
            template = tokens[k + 3][2]
            # No words between two values: the matching cannot tell where the first one ends.
            adjacent = bool(re.search(r"\}\s*\{", template))
            blanks = [a for a in args if a[0] == "str" and a[2] == ""]
            conditional = any(a[:2] == ("ident", "if") for a in args)
            rows.append((path.name, tok[3], template, bool(blanks) or conditional, adjacent))
    print(f"{len(rows)} trf! calls")
    for name, line, template, empty, adjacent in rows:
        if empty or adjacent or sys.argv[2:] == ["--all"]:
            mark = ("EMPTY-VALUE " if empty else "") + ("ADJACENT " if adjacent else "")
            print(f"{mark:23.23s}{name}:{line}: {tools.one_line(template)[:110]}")


if __name__ == "__main__":
    main()
