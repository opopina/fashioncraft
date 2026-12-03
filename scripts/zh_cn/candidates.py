"""The interface text among the literals of inventory.py, file by file.

    python -I candidates.py INVENTORY_TSV OUT_TSV [--file NAME.rs]

A literal is interface text here when it is the argument of a drawing call (a widget, a
tooltip, a window title: kind A), or looks like words a person reads and is not an argument
of a call that is not about drawing (kind B: a `format!`, a match arm, a constant, a message).
`use` is as inventory.py writes it.
"""
import collections
import re
import sys
from pathlib import Path

DRAWING = {
    "label", "small", "small_button", "heading", "strong", "weak", "hint", "text", "caption",
    "title", "tooltip", "tooltip_text", "on_hover_text", "on_disabled_hover_text", "hint_text",
    "group_title", "info_tip", "section", "prop_row", "pane_title", "collapsing",
    "separator_text", "set_title", "menu_button", "submenu", "selectable_value",
    "selectable_label", "radio_value", "toggle_value", "checkbox", "link", "hyperlink_to",
    "colored_label", "RichText::new", "Button::new", "Label::new", "CollapsingHeader::new",
    "Window::new", "ComboBox::from_label", "ComboBox::selected_text", "item", "button",
}
THROUGH_UI = re.compile(r"(^|\.)(ui|row|inner|body|header|footer|bar|col|cell|line|panel|dlg|dialog|popup|menu|tooltip|card|section|grid|list|strip|toolbar|rail|tile)\.")
# Calls whose argument is for a program, a file or a log, not for a person reading the screen.
NOT_FOR_READING = re.compile(
    r"^(Err|ok_or|ok_or_else|expect|eprintln!|println!|print!|panic!|unreachable!|todo!|unimplemented!|"
    r"assert!|assert_eq!|debug!|info!|warn!|error!|trace!|log!|json!|entry!|write!|writeln!|"
    r"env!|include_bytes!|include_str!|concat!|args\.get|\.get|\.join|\.with_extension|"
    r"add_filter|set_file_name|id_salt|from_id_salt|var|var_os|push|insert|remove|contains|"
    r"starts_with|ends_with|split|find|parse|replace|eq|ne|cmp|lit)"
)
WORDS = re.compile(r"[A-Za-z]{2,}")
MARKS = re.compile(r"^[\W\d_]*$")


def kind(use, text):
    name = use.rsplit("::", 1)[-1].rsplit(".", 1)[-1].rstrip("!")
    if name in ("tr", "tr_any", "status"):
        return None
    if name in DRAWING or THROUGH_UI.search(use) and name not in ("add",):
        return "A"
    if len(text) < 3 or MARKS.search(text) or not WORDS.search(text):
        return None
    if use in ("array", "braces") or NOT_FOR_READING.match(use) or use.endswith(("!", ".get", ".join")):
        if use != "format!":
            return None
    # Words a person reads: a sentence, or a name with a capital and no code marks.
    words = re.sub(r"\{[^{}]*\}", " ", text)
    sentence = re.search(r"[A-Za-z]{2,} [A-Za-z{2,}]", words) or len(re.findall(r"[A-Za-z]{2,}", words)) > 1
    if not (sentence or re.fullmatch(r"[A-Z][a-z]+( [A-Za-z0-9’'-]+)*[.?!…—]*", text)):
        return None
    if re.search(r"[=:/\\<>\[\]|]|\.\w+$", text):
        return None
    return "B"


def main():
    src, out = sys.argv[1:3]
    only = sys.argv[4:5]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    rows = []
    for line in Path(src).read_text(encoding="utf-8").splitlines():
        file, number, use, text = line.split("\t", 3)
        k = kind(use, text)
        if k:
            rows.append((file, int(number), k, use, text))
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        for row in rows:
            fh.write("\t".join(map(str, row)) + "\n")
    if only:
        for row in rows:
            if row[0] == only[0]:
                print(f"{row[1]:5d} {row[2]} {row[3]:28.28s} {row[4][:110]}")
        return
    per_file = collections.defaultdict(lambda: [0, 0, 0])
    for file, _, k, _, text in rows:
        per_file[file][0 if k == "A" else 1] += 1
        per_file[file][2] += len(text)
    print(f"{sum(1 for r in rows if r[2] == 'A')} A + {sum(1 for r in rows if r[2] == 'B')} B "
          f"in {len(per_file)} files, {sum(len(r[4]) for r in rows)} characters")
    for file, (a, b, chars) in sorted(per_file.items(), key=lambda kv: -sum(kv[1][:2])):
        print(f"  {a:3d} A {b:3d} B {chars:6d} ch  {file}")


if __name__ == "__main__":
    main()
