"""Every character the Chinese interface text uses, and which font draws it.

    python -I coverage.py REPO_DIR ZH_DIR NOTO_SC_FONT INTER_FONT EGUI_DEFAULT_FONTS_DIR

The stack is the application's: Inter first, then Noto Sans SC, then egui's fallback fonts.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import fc_i18n_tools as tools  # noqa: E402
import otf_info  # noqa: E402


def main():
    repo, zh_dir, noto, inter, egui_fonts = sys.argv[1:6]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    entries, zh, problems = tools.check(repo, tools.extract(repo), zh_dir)
    assert not problems, problems
    stack = [("Inter", inter), ("Noto Sans SC", noto)]
    for name in ["NotoEmoji-Regular.ttf", "emoji-icon-font.ttf", "Ubuntu-Light.ttf", "Hack-Regular.ttf"]:
        for path in Path(egui_fonts).rglob(name):
            stack.append((name, path))
    coverage = []
    for name, path in stack:
        _, tables = otf_info.read_font(path)
        coverage.append((name, otf_info.code_points(tables)))
    used = {}
    for e in entries:
        for char in zh[(e["table"], e["idx"])][0]:
            used.setdefault(char, set()).add(e["key"][:40])
    missing = []
    drawn = {}
    for char in sorted(used):
        if ord(char) < 128:
            continue
        font = next((name for name, have in coverage if ord(char) in have), None)
        if font is None:
            missing.append(char)
        else:
            drawn.setdefault(font, []).append(char)
    print(f"{len(used)} distinct characters in the Chinese text")
    for name, chars in drawn.items():
        shown = "".join(c for c in chars if ord(c) < 0x2E80)
        print(f"{name}: {len(chars)} characters" + (f" (symbols: {shown})" if shown else ""))
    for char in missing:
        print(f"NO GLYPH: U+{ord(char):04X} {char} in {sorted(used[char])[:3]}")
    print("OK" if not missing else f"{len(missing)} characters without a glyph")


if __name__ == "__main__":
    main()
