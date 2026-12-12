"""Ferramentas para o texto da interface em português do Brasil.

Cada linha de `PT_DIR/*.tsv` é uma tradução indexada pelo texto exato em inglês:

    key<TAB>English<TAB>Portuguese      texto das tabelas (i18n, grading_ui, home)
    status<TAB>English<TAB>Portuguese   template de `i18n::STATUS_TEMPLATES`
    extra<TAB>English<TAB>Portuguese    texto com valores passado por `trf!`

Linhas que começam com `#` são comentários. Texto sem linha aqui cai para o inglês.

    python3 -I fc_i18n_tools.py check PT_DIR REPO_DIR
    python3 -I fc_i18n_tools.py missing PT_DIR REPO_DIR
    python3 -I fc_i18n_tools.py generate PT_DIR OUT_RS
"""
import re
import subprocess
import sys
from pathlib import Path

ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "\\": "\\"}


def decode(text):
    out, i = [], 0
    while i < len(text):
        if text[i] == "\\" and i + 1 < len(text) and text[i + 1] in ESCAPES:
            out.append(ESCAPES[text[i + 1]])
            i += 2
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def read_pt(pt_dir):
    rows, problems, seen, pending = [], [], {}, []
    for path in sorted(Path(pt_dir).glob("*.tsv")):
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 3:
                problems.append(f"{path.name}:{number}: esperadas 3 colunas")
                continue
            kind, english, portuguese = (decode(p) for p in parts)
            kind = kind.strip()
            if kind not in ("key", "status", "extra"):
                problems.append(f"{path.name}:{number}: tipo desconhecido {kind!r}")
                continue
            if not english:
                problems.append(f"{path.name}:{number}: texto inglês vazio")
                continue
            if not portuguese:
                # A line with no translation is pending work: keep its key for `missing`.
                pending.append((kind, english))
                continue
            if english.count("{}") != portuguese.count("{}"):
                problems.append(
                    f"{path.name}:{number}: placeholders divergem: {english!r} / {portuguese!r}"
                )
            if "  " in portuguese:
                problems.append(f"{path.name}:{number}: espaço duplo")
            key = (kind, english)
            if key in seen:
                if seen[key] != portuguese:
                    problems.append(f"{path.name}:{number}: tradução conflitante para {english!r}")
                continue
            seen[key] = portuguese
            rows.append((kind, english, portuguese))
    return rows, problems, pending


def rust_string(text):
    text = text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t")
    return f'"{text}"'


TAIL = r'''
/// Um valor preenchido por um template de status: sua tradução quando a tabela a tem
/// ("subtract"), senão um valor contado com o substantivo em português ("3 pieces" → "3 peças").
pub(super) fn template_value(value: &str) -> String {
    portuguese(value).map_or_else(|| counted_nouns(value), str::to_owned)
}

/// Um valor preenchido por uma mensagem `trf!`: contado quando é "3 pieces", mantido como está
/// quando é um nome próprio.
pub(super) fn counted_value(value: &str) -> String {
    counted_nouns(value)
}

/// Um valor contado como "3 pieces" ou "1 pin", com o substantivo em português.
fn counted_nouns(value: &str) -> String {
    const NOUNS: &[(&str, &str)] = &[
        ("pieces", "peças"), ("piece", "peça"), ("panels", "peças"), ("panel", "peça"),
        ("pins", "alfinetes"), ("pin", "alfinete"), ("frames", "quadros"), ("frame", "quadro"),
        ("seams", "costuras"), ("seam", "costura"), ("segments", "segmentos"),
        ("segment", "segmento"), ("points", "pontos"), ("point", "ponto"),
        ("guides", "guias"), ("guide", "guia"), ("keys", "keyframes"), ("key", "keyframe"),
    ];
    match value.split_once(' ') {
        Some((number, noun)) if number.chars().all(|c| c.is_ascii_digit()) => NOUNS
            .iter()
            .find(|(en, _)| *en == noun)
            .map_or_else(|| value.to_string(), |(_, pt)| format!("{number} {pt}")),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_values_are_portuguese() {
        assert_eq!(counted_value("3 pieces"), "3 peças");
        assert_eq!(counted_value("1 pin"), "1 alfinete");
        assert_eq!(counted_value("40 frames"), "40 quadros");
        assert_eq!(counted_value("12"), "12");
        assert_eq!(counted_value("shirt front"), "shirt front");
    }
}
'''


def generate(rows, out_path):
    out = [
        "//! Texto da interface em português do Brasil, indexado pelo inglês como as tabelas em",
        "//! espanhol. Gerado por `scripts/pt_br/fc_i18n_tools.py generate` a partir de",
        "//! `scripts/pt_br/pt/*.tsv`: edite esses arquivos, não este. Texto sem linha cai para o inglês.",
        "//!",
        "//! [`portuguese`] traz o texto das tabelas; [`STATUS_TEMPLATES`] as mensagens de status com",
        "//! valores; [`TEMPLATES`] as outras mensagens com valores, indexadas pela string de formato.",
        "",
        "/// Português da interface; `None` para texto que não é seu.",
        "pub(super) fn portuguese(text: &str) -> Option<&'static str> {",
        "    Some(match text {",
    ]
    for kind, english, portuguese in rows:
        if kind != "status":
            out.append(f"        {rust_string(english)} => {rust_string(portuguese)},")
    out += [
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// Mensagens de status que carregam dados: cada `{}` é um valor, mantido na tradução na",
        "/// mesma ordem.",
        "pub(super) const STATUS_TEMPLATES: &[(&str, &str)] = &[",
    ]
    for kind, english, portuguese in rows:
        if kind == "status":
            out.append(f"        ({rust_string(english)}, {rust_string(portuguese)}),")
    out += [
        "];",
        "",
        "/// Outras mensagens com valores, indexadas pela string de formato, a mais longa primeiro.",
        "pub(super) const TEMPLATES: &[(&str, &str)] = &[",
    ]
    for kind, english, portuguese in sorted(
        (r for r in rows if r[0] == "extra" and "{}" in r[1]), key=lambda r: -len(r[1])
    ):
        out.append(f"        ({rust_string(english)}, {rust_string(portuguese)}),")
    out += ["];", "", TAIL]
    Path(out_path).write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    subprocess.run(["rustfmt", "--edition", "2024", out_path], check=True)


def repo_entries(repo):
    """As chaves em inglês das tabelas de espanhol e dos textos passados por tr_ui/trf!."""
    import importlib.util

    path = Path(repo) / "scripts/zh_cn/fc_i18n_tools.py"
    spec = importlib.util.spec_from_file_location("zh_i18n_tools", path)
    zh = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(zh)
    entries = zh.extract(repo)
    keys = {("status" if e["table"] == "status" else "key", e["key"]) for e in entries}
    spanish = {e["key"] for e in entries if e["table"] != "status"}
    for english, _, _ in zh.wrapped_literals(repo):
        if english not in spanish:
            keys.add(("extra", english))
    return keys


def main(argv):
    if len(argv) < 2 or argv[0] not in ("check", "generate", "missing"):
        sys.exit(__doc__)
    command, pt_dir, *more = argv
    rows, problems, pending = read_pt(pt_dir)
    for problem in problems:
        print(problem)
    if problems:
        sys.exit(f"{len(problems)} problemas")
    kinds = {}
    for kind, _, _ in rows:
        kinds[kind] = kinds.get(kind, 0) + 1
    print(f"traduzidas: {len(rows)} ({', '.join(f'{k}={v}' for k, v in sorted(kinds.items()))})")
    if more and Path(more[0]).is_dir():
        needed = repo_entries(more[0])
        done = {(kind, english) for kind, english, _ in rows}
        missing = sorted(needed - done - set(pending))
        print(
            f"cobertura: {len(needed) - len(missing) - len(pending)}/{len(needed)} "
            f"({len(pending)} pendentes no TSV)"
        )
        if command == "missing":
            for kind, english in missing:
                print(f"{kind}\t{english}\t")
    if command == "generate":
        generate(rows, more[0])
        print(f"escrito {more[0]}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    main(sys.argv[1:])
