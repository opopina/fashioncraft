"""The texts of the bundled template catalog (src/template_catalog.rs): title and description
of every entry, one per line, for the lookup and the translation file.

    python -I catalog_texts.py REPO_DIR OUT_TXT
"""
import re
import sys
from pathlib import Path


def main():
    src = (Path(sys.argv[1]) / "src/template_catalog.rs").read_text(encoding="utf-8")
    # A literal as Rust reads it: a break after a backslash takes the indentation with it.
    def literal(text):
        text = re.sub(r"\\\s*\n\s*", "", text)
        return text.replace('\\"', '"').replace("\\n", "\n")

    entries = re.findall(
        r'entry!\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",', src)
    out = []
    for _, title, description in entries:
        out.append(literal(title))
        out.append(literal(description))
    Path(sys.argv[2]).write_text("".join(line + "\n" for line in out), encoding="utf-8", newline="\n")
    print(len(entries), "entries,", len(out), "texts ->", sys.argv[2])


if __name__ == "__main__":
    main()
