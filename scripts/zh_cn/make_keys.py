"""The English keys as a reading file for translating: `table idx<TAB>English[<TAB>Spanish]`.

The Spanish is kept for short keys only, where the English alone is ambiguous.

    python -I make_keys.py ES_TABLE_JSON OUT_TSV
"""
import json
import sys
from pathlib import Path


def one_line(text):
    return text.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


es = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
rows = []
for e in es:
    row = f"{e['table']} {e['idx']}\t{one_line(e['key'])}"
    if len(e["key"]) <= 25:
        row += "\t" + one_line(e["es"])
    rows.append(row)
Path(sys.argv[2]).write_text("\n".join(rows) + "\n", encoding="utf-8", newline="\n")
print(f"{len(rows)} lines, {sum(map(len, rows))} characters")
