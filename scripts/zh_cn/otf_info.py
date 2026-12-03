"""Read what an OpenType file says of itself, with the standard library only.

    python -I otf_info.py FONT
        Its names, its glyph count and the Unicode ranges its cmap covers.
    python -I otf_info.py FONT --chars FILE [FILE...]
        The characters of the UTF-8 text files the font has no glyph for.

    python -I otf_info.py FONT --table cmap
        The raw ranges, first code point and last of each, one per line.
"""
import struct
import sys
from pathlib import Path


def read_font(path):
    data = Path(path).read_bytes()
    assert data[:4] in (b"OTTO", b"\x00\x01\x00\x00", b"true"), f"{path} is not an OpenType font"
    count = struct.unpack(">H", data[4:6])[0]
    tables = {}
    for k in range(count):
        tag, _, offset, length = struct.unpack(">4sIII", data[12 + 16 * k:28 + 16 * k])
        tables[tag.decode("latin-1")] = data[offset:offset + length]
    return data, tables


def names(tables):
    """name ID -> [(platform, encoding, language, text)]."""
    t = tables["name"]
    fmt, count, strings = struct.unpack(">HHH", t[:6])
    out = {}
    for k in range(count):
        platform, encoding, language, name_id, length, offset = struct.unpack(">HHHHHH", t[6 + 12 * k:18 + 12 * k])
        raw = t[strings + offset:strings + offset + length]
        if platform in (0, 3):
            text = raw.decode("utf-16-be", "replace")
        else:
            text = raw.decode("mac_roman", "replace")
        out.setdefault(name_id, []).append((platform, encoding, language, text))
    return out


def code_points(tables):
    """The code points with a glyph, from every cmap subtable."""
    t = tables["cmap"]
    found = set()
    for k in range(struct.unpack(">H", t[2:4])[0]):
        platform, encoding, offset = struct.unpack(">HHI", t[4 + 8 * k:12 + 8 * k])
        fmt = struct.unpack(">H", t[offset:offset + 2])[0]
        if fmt == 4:
            seg_x2 = struct.unpack(">H", t[offset + 6:offset + 8])[0]
            ends = struct.unpack(f">{seg_x2 // 2}H", t[offset + 14:offset + 14 + seg_x2])
            starts = struct.unpack(f">{seg_x2 // 2}H", t[offset + 16 + seg_x2:offset + 16 + 2 * seg_x2])
            for lo, hi in zip(starts, ends):
                if hi != 0xFFFF or lo != 0xFFFF:
                    found.update(range(lo, hi + 1))
        elif fmt == 12:
            groups = struct.unpack(">I", t[offset + 12:offset + 16])[0]
            for g in range(groups):
                lo, hi, _ = struct.unpack(">III", t[offset + 16 + 12 * g:offset + 28 + 12 * g])
                found.update(range(lo, hi + 1))
    return found


def ranges(points):
    out = []
    for p in sorted(points):
        if out and out[-1][1] + 1 == p:
            out[-1][1] = p
        else:
            out.append([p, p])
    return out


def main():
    font, *rest = sys.argv[1:]
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    _, tables = read_font(font)
    if rest[:1] == ["--chars"]:
        have = code_points(tables)
        for file in rest[1:]:
            text = Path(file).read_text(encoding="utf-8")
            missing = sorted({c for c in text if ord(c) > 127 and ord(c) not in have})
            print(f"{file}: {len(missing)} characters without a glyph"
                  + ("".join(f" U+{ord(c):04X} {c}" for c in missing) if missing else ""))
        return
    if rest[:1] == ["--table"] and rest[1:2] == ["cmap"]:
        for lo, hi in ranges(code_points(tables)):
            print(f"U+{lo:04X} U+{hi:04X} {hi - lo + 1}")
        return
    for name_id, title in [(0, "copyright"), (1, "family"), (2, "style"), (5, "version"),
                           (13, "license"), (14, "license URL")]:
        for platform, encoding, language, text in names(tables).get(name_id, []):
            if platform == 3 and language == 0x409:
                print(f"{title}: {text}")
    have = code_points(tables)
    print(f"code points with a glyph: {len(have)}")
    print(f"CJK Unified Ideographs (U+4E00..U+9FFF): {sum(0x4E00 <= p <= 0x9FFF for p in have)} of 20992")
    print(f"CJK Extension A (U+3400..U+4DBF): {sum(0x3400 <= p <= 0x4DBF for p in have)} of 6592")
    print(f"CJK Symbols and Punctuation (U+3000..U+303F): {sum(0x3000 <= p <= 0x303F for p in have)} of 64")
    print(f"Halfwidth and Fullwidth Forms (U+FF00..U+FFEF): {sum(0xFF00 <= p <= 0xFFEF for p in have)} of 240")
    print(f"Hangul Syllables: {sum(0xAC00 <= p <= 0xD7AF for p in have)}; Kana: "
          f"{sum(0x3040 <= p <= 0x30FF for p in have)}; Emoji (U+1F300..U+1FAFF): "
          f"{sum(0x1F300 <= p <= 0x1FAFF for p in have)}")


if __name__ == "__main__":
    main()
