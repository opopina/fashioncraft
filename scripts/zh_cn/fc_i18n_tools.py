"""Tools for FashionCraft's hand-written interface translations.

    python -I fc_i18n_tools.py extract REPO_DIR OUT_JSON
        The Spanish tables (i18n::spanish, grading_ui::spanish, home::spanish, STATUS_TEMPLATES)
        as a JSON list: table, idx, key, es, key_src, file, line.
    python -I fc_i18n_tools.py work IN_JSON OUT_TSV
        One line per entry for translating: table, idx, English, Spanish.
    python -I fc_i18n_tools.py check REPO_DIR ZH_DIR_OR_FILE [--extras-only]
        Report missing, extra, duplicated or malformed Chinese lines. One file with
        `--extras-only` checks what it adds alone. ZH_DIR/*.tsv hold one line
        per string: `table idx<TAB>Chinese`, or `extra <English><TAB>Chinese` for a key of the
        Chinese table alone: the values the status templates fill in, and the interface text
        drawn where no `Language` value is at hand (`i18n::tr_ui`, `i18n::trf!`).
    python -I fc_i18n_tools.py generate REPO_DIR ZH_DIR OUT_RS
        Write the Rust source of the Chinese table from the checked lines, then rustfmt it.
    python -I fc_i18n_tools.py lookup REPO ZH_DIR IN_TXT
        For each line of IN_TXT, an English text (`\n` for a line break): its Chinese when the
        tables have it, else MISSING. To translate only what is not there yet.

`key_src` is the key's own source text (its Rust literal), copied into the generated match so the
Chinese table is keyed by exactly the bytes the Spanish one is.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

SIMPLE_ESCAPES = {
    "n": "\n", "t": "\t", "r": "\r", "\\": "\\", '"': '"', "'": "'", "0": "\0",
}


def lex(src):
    """Rust tokens as (kind, source_text, value, line); kinds: str, ident, punct, char."""
    tokens = []
    i, n, line = 0, len(src), 1
    while i < n:
        c = src[i]
        if c == "\n":
            line += 1
            i += 1
            continue
        if c in " \t\r":
            i += 1
            continue
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
            continue
        if src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth += 1
                    j += 2
                elif src.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    line += src[j] == "\n"
                    j += 1
            i = j
            continue
        start = i
        raw = re.match(r'b?r(#*)"', src[i:])
        if raw and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            close = '"' + raw.group(1)
            j = src.index(close, i + raw.end())
            text = src[i:j + len(close)]
            tokens.append(("str", text, src[i + raw.end():j], line, start))
            line += text.count("\n")
            i = j + len(close)
            continue
        if c == '"':
            start_line = line
            j = i + 1
            buf = []
            while True:
                ch = src[j]
                if ch == '"':
                    j += 1
                    break
                if ch == "\\":
                    e = src[j + 1]
                    if e == "\n" or (e == "\r" and src[j + 2] == "\n"):
                        # A string continued on the next line: the break and the indent go.
                        j += 3 if e == "\r" else 2
                        while j < n and src[j] in " \t\r\n":
                            line += src[j] == "\n"
                            j += 1
                        continue
                    if e in SIMPLE_ESCAPES:
                        buf.append(SIMPLE_ESCAPES[e])
                        j += 2
                    elif e == "x":
                        buf.append(chr(int(src[j + 2:j + 4], 16)))
                        j += 4
                    elif e == "u":
                        assert src[j + 2] == "{", src[j:j + 12]
                        k = src.index("}", j)
                        buf.append(chr(int(src[j + 3:k], 16)))
                        j = k + 1
                    else:
                        raise ValueError(f"unknown escape {src[j:j + 2]!r} at line {line}")
                    continue
                if ch == "\n":
                    raise ValueError(f"unterminated string at line {start_line}")
                buf.append(ch)
                j += 1
            tokens.append(("str", src[i:j], "".join(buf), start_line, start))
            i = j
            continue
        if c == "'":
            if src[i + 1] == "\\":
                j = src.index("'", i + 2)
                tokens.append(("char", src[i:j + 1], None, line, start))
                i = j + 1
                continue
            if src[i + 2] == "'" and src[i + 1] != "'":
                tokens.append(("char", src[i:i + 3], None, line, start))
                i += 3
                continue
            tokens.append(("punct", "'", None, line, start))
            i += 1
            continue
        ident = re.match(r"[A-Za-z_][A-Za-z0-9_]*", src[i:])
        if ident:
            tokens.append(("ident", ident.group(0), None, line, start))
            i += len(ident.group(0))
            continue
        if src.startswith("=>", i):
            tokens.append(("punct", "=>", None, line, start))
            i += 2
            continue
        tokens.append(("punct", c, None, line, start))
        i += 1
    return tokens


def body_bounds(src, head):
    """The token range inside the braces of the function or constant whose source starts with `head`."""
    at = src.index(head) + len(head)
    tokens = lex(src)
    # The first `{` (a match) or `[` (a slice) after the head opens the body.
    open_k = next(k for k, t in enumerate(tokens) if t[4] >= at and t[0] == "punct" and t[1] in "{[")
    kind = tokens[open_k][1]
    close = "}" if kind == "{" else "]"
    depth = 0
    for k in range(open_k, len(tokens)):
        if tokens[k][0] == "punct" and tokens[k][1] == kind:
            depth += 1
        elif tokens[k][0] == "punct" and tokens[k][1] == close:
            depth -= 1
            if depth == 0:
                return tokens, open_k + 1, k
    raise ValueError(f"unbalanced {head}")


def string_consts(src):
    """`const NAME: &str = "..."` of a file, by name."""
    found = {}
    for m in re.finditer(r'const\s+([A-Z_0-9]+)\s*:\s*&str\s*=\s*("((?:[^"\\]|\\.)*)")', src):
        tokens = lex(m.group(2))
        found[m.group(1)] = (tokens[0][2], tokens[0][1])
    return found


def match_arms(tokens, lo, hi, consts, where):
    """`"key" => "value"` and `KEY => { "value" }` arms between tokens lo and hi."""
    arms = []
    k = lo
    while k < hi:
        kind, text, real, line = tokens[k][:4]
        if kind not in ("str", "ident") or k + 1 >= hi or tokens[k + 1][:2] != ("punct", "=>"):
            k += 1
            continue
        value = tokens[k + 2]
        if value[0] == "punct" and value[1] == "{":
            assert tokens[k + 3][0] == "str" and tokens[k + 4][:2] == ("punct", "}"), (where, line)
            value = tokens[k + 3]
            k_next = k + 5
        else:
            k_next = k + 3
        if value[0] != "str":
            # `_ => return None`
            k = k_next
            continue
        if kind == "ident":
            real, text = consts[text]
        arms.append((real, text, value[2], value[1], line))
        k = k_next
    return arms


def tuples(tokens, lo, hi):
    """`("key", "value")` pairs between tokens lo and hi."""
    out = []
    k = lo
    while k < hi:
        if tokens[k][0] == "punct" and tokens[k][1] == "(" and tokens[k + 1][0] == "str":
            a, b = tokens[k + 1], tokens[k + 3]
            assert tokens[k + 2][:2] == ("punct", ",") and b[0] == "str", b
            out.append((a[2], a[1], b[2], b[1], a[3]))
            k += 5
        else:
            k += 1
    return out


TABLES = [
    # table, file, head, kind
    ("status", "src/atelier/i18n.rs", "const STATUS_TEMPLATES: &[(&str, &str)]", "tuples"),
    ("i18n", "src/atelier/i18n.rs", "fn spanish(", "arms"),
    ("grading", "src/atelier/grading_ui.rs", "pub(super) fn spanish(", "arms"),
    ("home", "src/atelier/home.rs", "pub(super) fn spanish(", "arms"),
]


def extract(repo):
    entries = []
    for table, rel, head, kind in TABLES:
        path = Path(repo) / rel
        src = path.read_text(encoding="utf-8")
        tokens, lo, hi = body_bounds(src, head)
        consts = string_consts(src)
        rows = tuples(tokens, lo, hi) if kind == "tuples" else match_arms(tokens, lo, hi, consts, rel)
        for idx, (key, key_src, es, es_src, line) in enumerate(rows):
            entries.append({
                "table": table, "idx": idx, "key": key, "es": es,
                "key_src": key_src, "es_src": es_src, "file": rel, "line": line,
            })
    return entries


def one_line(text):
    return text.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


def from_one_line(text):
    """`\n` as a line break, `\t` as a tab, `\\` as a backslash; any other backslash stays."""
    out, i = [], 0
    while i < len(text):
        c = text[i]
        if c == "\\" and i + 1 < len(text) and text[i + 1] in "nt\\":
            out.append({"n": "\n", "t": "\t", "\\": "\\"}[text[i + 1]])
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def write_work(entries, out):
    lines = []
    for e in entries:
        lines.append("\t".join([e["table"], str(e["idx"]), one_line(e["key"]), one_line(e["es"])]))
    Path(out).write_text("\n".join(lines) + "\n", encoding="utf-8")


IDENTICAL_OK = {"OBJ…", "FBX…", "glTF…", "Alembic…", "USD…", "glTF / GLB…", "English", "Español",
                "Gizmo", "A4", "A3", "Letter", "UV"}


def placeholders(text):
    """The placeholders of a format string, `{}` or `{name}` or `{:.2}`, past the `{{` escapes."""
    return re.findall(r"\{[^{}]*\}", text.replace("{{", "").replace("}}", ""))


# A bracket, a comma, a colon or a period of English next to a Chinese character: the Chinese
# has its own, full-width.
HALF_WIDTH = re.compile(
    r"(?<=[\u4e00-\u9fff])[(),;:?!.'\"]|[(),;:?!.'\"](?=[\u4e00-\u9fff])"
    r"|(?<=[\u4e00-\u9fff])\.(?![0-9A-Za-z])"
)


def read_zh(zh_dir):
    """(table, idx) -> (Chinese, file, line); the extra keys as entries; the malformed lines reported.

    A line is `table idx<TAB>Chinese`, or `extra <English><TAB>Chinese` for a key the Spanish
    tables lack: the values the status templates fill in, such as "subtract" or "left hand",
    and the text drawn where no `Language` value is at hand, with its format strings, whose
    Chinese keeps a `{}` for every value in the same order. A key and a Chinese text are each
    written on one line: `\\n` is a line break, `\\t` a tab and `\\\\` a backslash.
    """
    found, extras, problems = {}, [], []
    paths = [Path(zh_dir)] if Path(zh_dir).is_file() else sorted(Path(zh_dir).glob("*.tsv"))
    for path in paths:
        for no, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
            line = line.rstrip("\r")
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 2:
                problems.append(f"{path.name}:{no}: not two tab-separated fields: {line[:60]!r}")
                continue
            head, text = parts[0].strip(), from_one_line(parts[1])
            if head.startswith("extra "):
                # The key as the code reads it, named by its one-line form.
                english = from_one_line(head[6:])
                if not english.strip():
                    problems.append(f"{path.name}:{no}: empty extra key: {line[:60]!r}")
                extras.append({"table": "extra", "idx": one_line(english), "key": english,
                               "required": False})
                key = ("extra", one_line(english))
            else:
                table, _, idx = head.partition(" ")
                if not idx.isdigit():
                    problems.append(f"{path.name}:{no}: not 'table idx' or 'extra text': {line[:60]!r}")
                    continue
                key = (table, int(idx))
            if key in found:
                problems.append(f"{path.name}:{no}: {key} given twice")
            found[key] = (text, path.name, no)
    return found, extras, problems


def rust_string(text):
    """A Rust string literal for `text`, in the source style of the Spanish tables."""
    text = text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t")
    return f'"{text}"'


def check(repo, entries, zh_dir, extras_only=False):
    """The Chinese lines with the entries they translate (the Spanish tables, then the extra
    keys), and what is wrong with them. `extras_only` reads one file of extra keys alone, as
    while they are being written."""
    zh, extras, problems = read_zh(zh_dir)
    for e in entries:
        e["required"] = not extras_only
    entries = entries + extras
    missing = [e for e in entries if e["required"] and (e["table"], e["idx"]) not in zh]
    for e in missing:
        problems.append(f"missing {e['table']} {e['idx']}: {one_line(e['key'])[:70]}")
    known = {(e["table"], e["idx"]) for e in entries}
    for k in sorted(zh):
        if k not in known and not extras_only:
            problems.append(f"extra {k[0]} {k[1]}: not a key to translate")
    # An extra the Spanish tables have a key of would say it twice.
    table_keys = {e["key"] for e in entries if e["table"] != "extra"}
    for e in extras:
        if e["key"] in table_keys:
            problems.append(f"extra {one_line(e['key'])[:60]!r}: already a key of the Spanish tables")
    for e in entries:
        got = zh.get((e["table"], e["idx"]))
        if got is None:
            continue
        where = f"{e['table']} {e['idx']}"
        text = got[0]
        if not text.strip():
            problems.append(f"empty {where}")
        # As many values in the Chinese, each as a plain `{}`.
        if len(placeholders(e["key"])) != text.count("{}") or any(p != "{}" for p in placeholders(text)):
            problems.append(f"{where}: values {len(placeholders(e['key']))} -> {text.count('{}')}: "
                            f"{one_line(e['key'])[:50]!r} = {text[:40]!r}")
        if re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f]", text):
            problems.append(f"{where}: control character")
        if text != text.strip() and e["key"] == e["key"].strip():
            problems.append(f"{where}: leading or trailing whitespace: {text!r}")
        if text == e["key"] and text not in IDENTICAL_OK:
            problems.append(f"{where}: same as English: {text[:60]!r}")
        if re.search(r"\u3000|(?<=[\u4e00-\u9fff])[ ,;:](?=[\u4e00-\u9fff])", text):
            problems.append(f"{where}: ASCII space or punctuation between Chinese characters: {text[:60]!r}")
        if re.search(r"  +", text) and "  " not in e["key"]:
            problems.append(f"{where}: double space")
        if HALF_WIDTH.search(text):
            problems.append(f"{where}: half-width punctuation by a Chinese character: {text[:60]!r}")
    return entries, zh, problems


def generate(entries, zh, out_path):
    """The Rust module: one match in the Spanish lookup order (grading, home, the rest, the
    extra keys), a key kept once; the status templates; the templates of the extra keys."""
    by_table, seen = {}, set()
    for e in entries:
        if e["key"] not in seen:
            seen.add(e["key"])
            by_table.setdefault(e["table"], []).append(e)
    out = [
        "//! Chinese (Simplified) interface text, keyed by the English as the Spanish tables are.",
        "//!",
        "//! [`chinese`] holds the grading, home and general text in one table, in the order the",
        "//! Spanish lookup tries theirs, and the keys of the Chinese table alone;",
        "//! [`STATUS_TEMPLATES`] the status messages that carry values; [`TEMPLATES`] the other",
        "//! messages with values, keyed by their format string.",
        "",
        "/// Chinese for the interface; `None` for text that is not its own.",
        "pub(super) fn chinese(text: &str) -> Option<&'static str> {",
        "    Some(match text {",
    ]
    for table in ("grading", "home", "i18n", "extra"):
        for e in by_table.get(table, []):
            out.append(f"        {rust_string(e['key'])} => {rust_string(zh[(table, e['idx'])][0])},")
    out += [
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// Status messages that carry data, as templates: each `{}` stands for a value, kept as it",
        "/// is in the translation, in the same order.",
        "pub(super) const STATUS_TEMPLATES: &[(&str, &str)] = &[",
    ]
    for e in by_table["status"]:
        out.append(f"        ({rust_string(e['key'])}, {rust_string(zh[('status', e['idx'])][0])}),")
    out += [
        "];",
        "",
        "/// Messages of the interface that carry values, past the Spanish status templates: the",
        "/// format string as it is written, and its Chinese with a `{}` for every value, in the",
        "/// same order. The longest first: the most particular match wins.",
        "pub(super) const TEMPLATES: &[(&str, &str)] = &[",
    ]
    templates = [e for e in by_table.get("extra", []) if placeholders(e["key"])]
    for e in sorted(templates, key=lambda e: -len(e["key"])):
        out.append(f"        ({rust_string(e['key'])}, {rust_string(zh[('extra', e['idx'])][0])}),")
    out += ["];", "", TAIL]
    Path(out_path).write_text("\n".join(out), encoding="utf-8", newline="\n")
    # The long arms as the Spanish tables lay them out, on a line of their own.
    subprocess.run(["rustfmt", "--edition", "2024", out_path], check=True)


TAIL = '''\
/// A value a status template fills in: its own translation when the table has one ("subtract",
/// "left hand"), else a counted value with its noun in Chinese ("3 pieces" is "3 个裁片").
pub(super) fn template_value(value: &str) -> String {
    chinese(value).map_or_else(|| counted_nouns(value), str::to_owned)
}

/// A value a message drawn with `trf!` fills in: a counted one with its noun in Chinese, any
/// other as it is (a name is never taken for a word of the table).
pub(super) fn counted_value(value: &str) -> String {
    counted_nouns(value)
}

/// A counted value such as "3 pieces" or "1 pin" with its noun in Chinese, which has no plural
/// forms: both English forms give the same words.
fn counted_nouns(value: &str) -> String {
    const NOUNS: &[(&str, &str)] = &[
        ("pieces", "个裁片"),
        ("piece", "个裁片"),
        ("panels", "个裁片"),
        ("panel", "个裁片"),
        ("pins", "个固定针"),
        ("pin", "个固定针"),
        ("frames", "帧"),
        ("frame", "帧"),
        ("seams", "条缝线"),
        ("seam", "条缝线"),
        ("segments", "个线段"),
        ("segment", "个线段"),
        ("points", "个点"),
        ("point", "个点"),
        ("guides", "条参考线"),
        ("guide", "条参考线"),
        ("keys", "个关键帧"),
        ("key", "个关键帧"),
    ];
    match value.split_once(' ') {
        Some((number, noun)) if number.chars().all(|c| c.is_ascii_digit()) => NOUNS
            .iter()
            .find(|(en, _)| *en == noun)
            .map_or_else(|| value.to_string(), |(_, zh)| format!("{number} {zh}")),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::*;

    #[test]
    fn values_are_words_of_the_table_or_counted() {
        assert_eq!(template_value("subtract"), "减选");
        assert_eq!(template_value("left hand"), "左手");
        assert_eq!(template_value("3 pieces"), "3 个裁片");
        assert_eq!(template_value("1 pin"), "1 个固定针");
        assert_eq!(template_value("40 frames"), "40 帧");
        assert_eq!(template_value("12"), "12");
        assert_eq!(template_value("shirt front"), "shirt front");
    }

    /// A message with values is said again in Chinese with the message's own values, whatever
    /// format they were written with.
    #[test]
    fn templates_are_said_again_with_their_values() {
        use super::super::i18n::{Language, message};

        // The format string with "1", "2"… where it has a placeholder.
        fn numbered(template: &str) -> String {
            let mut out = String::new();
            let mut rest = template;
            let mut k = 0;
            while let Some(at) = rest.find('{') {
                if rest[at..].starts_with("{{") {
                    out.push_str(&rest[..at + 2]);
                    rest = &rest[at + 2..];
                    continue;
                }
                out.push_str(&rest[..at]);
                let end = at + rest[at..].find('}').unwrap();
                k += 1;
                out.push_str(&k.to_string());
                rest = &rest[end + 1..];
            }
            out.push_str(rest);
            out.replace("{{", "{").replace("}}", "}")
        }

        Language::show(Language::Chinese);
        for (template, translation) in TEMPLATES {
            let text = numbered(template);
            assert_eq!(message(template, &text), numbered(translation), "{template}");
        }
        Language::show(Language::English);
        // A message the language has no words for stays as it is.
        assert_eq!(message("Not in the table {}", "Not in the table 1"), "Not in the table 1");
    }

    /// Every character of the table has a glyph in the workspace fonts: text without one
    /// would draw as empty boxes. The table is read from this file, a literal per piece.
    #[test]
    fn every_character_is_in_the_fonts() {
        let ctx = egui::Context::default();
        super::super::workspace::style(&ctx);
        // Fonts set on a context take effect on its next pass.
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let font = egui::FontId::proportional(13.);
        let table = include_str!("chinese.rs");
        let table = table.split("fn template_value").next().unwrap();
        let mut pieces = 0;
        for line in table.lines().filter(|line| line.starts_with("        ")) {
            let mut literal = false;
            for piece in line.split('"').skip(1) {
                literal = !literal;
                if literal && !piece.is_empty() {
                    pieces += 1;
                    let shown = ctx.fonts_mut(|f| f.has_glyphs(&font, piece));
                    assert!(shown, "no glyph for a character of {piece:?}");
                }
            }
        }
        assert!(pieces > 2500, "{pieces} pieces read from the table");
    }
}
'''


if __name__ == "__main__":
    # The console's code page is not UTF-8: write UTF-8 whatever it is.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    command, *args = sys.argv[1:]
    if command == "extract":
        entries = extract(args[0])
        Path(args[1]).write_text(json.dumps(entries, ensure_ascii=False, indent=0), encoding="utf-8")
        total = sum(len(e["key"]) for e in entries)
        print(f"{len(entries)} entries, {total} English characters; "
              + ", ".join(f"{t} {sum(e['table'] == t for e in entries)}" for t, _, _, _ in TABLES))
    elif command == "work":
        write_work(json.loads(Path(args[0]).read_text(encoding="utf-8")), args[1])
    elif command == "check":
        entries, zh, problems = check(args[0], extract(args[0]), args[1], "--extras-only" in args)
        print(f"{len(zh)} Chinese lines for {sum(e['required'] for e in entries)} Spanish entries "
              f"({sum(len(e['key']) for e in entries)} English characters)")
        for p in problems:
            print(p)
        print("OK" if not problems else f"{len(problems)} problems")
    elif command == "generate":
        entries, zh, problems = check(args[0], extract(args[0]), args[1])
        if problems:
            sys.exit(f"{len(problems)} problems; nothing generated")
        out_path = args[2]
        generate(entries, zh, out_path)
        print(f"wrote {out_path}")
    elif command == "lookup":
        entries, zh, _ = check(args[0], extract(args[0]), args[1])
        chinese = {e["key"]: zh[(e["table"], e["idx"])][0] for e in entries if (e["table"], e["idx"]) in zh}
        for line in Path(args[2]).read_text(encoding="utf-8").split("\n"):
            if line.strip():
                english = from_one_line(line.strip("\r"))
                print(f"{one_line(english)}\t{chinese.get(english, 'MISSING')}")
    else:
        sys.exit(__doc__)
