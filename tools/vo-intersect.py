"""Compute the characters that `is_upright` treats as upright but that UCD marks as
rotated (R) or transformed (Tr) in vertical writing mode.

Usage: python vo-intersect.py <VerticalOrientation.txt>
"""
import re
import sys
import unicodedata

path = sys.argv[1] if len(sys.argv) > 1 else r"C:\Users\mei\dsh\.research\vertical-typesetting\research\sinosphere\ucd\VerticalOrientation.txt"

# Ranges transcribed from crates/typst-layout/src/inline/vertical.rs::is_upright.
UPRIGHT = [
    (0x2E80, 0x2FFF), (0x3000, 0x303F), (0x3040, 0x30FF), (0x3100, 0x312F),
    (0x02EA, 0x02EB), (0x1100, 0x11FF), (0x3130, 0x318F), (0x3190, 0x31FF),
    (0x3200, 0x33FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xA000, 0xA4CF),
    (0xA960, 0xA97F), (0xAC00, 0xD7AF), (0xD7B0, 0xD7FF), (0xF900, 0xFAFF),
    (0xFE10, 0xFE1F), (0xFE30, 0xFE4F), (0xFE50, 0xFE6F), (0xFF00, 0xFFEF),
    (0x16FE0, 0x16FF6), (0x17000, 0x187FF), (0x18800, 0x18AFF), (0x18B00, 0x18CFF),
    (0x18D00, 0x18DFF), (0x18E00, 0x191DF), (0x1AFF0, 0x1B16F), (0x1B170, 0x1B2FF),
    (0x1D300, 0x1D35F), (0x1F200, 0x1F2FF), (0x20000, 0x3FFFF), (0x4DC0, 0x4DFF),
]
UPRIGHT_SINGLE = [0x00B7, 0x2014, 0x2015, 0x2018, 0x2019, 0x201C, 0x201D, 0x2020,
                  0x2021, 0x2026, 0x2030, 0x203B]


def is_upright(cp):
    if any(lo <= cp <= hi for lo, hi in UPRIGHT):
        return True
    if cp in UPRIGHT_SINGLE:
        return True
    return chr(cp).isspace()


vo = {}
with open(path, encoding="utf-8") as f:
    for line in f:
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        m = re.match(r"^([0-9A-Fa-f]{4,6})(?:\.\.([0-9A-Fa-f]{4,6}))?\s*;\s*(\S+)", line)
        if not m:
            continue
        lo = int(m.group(1), 16)
        hi = int(m.group(2), 16) if m.group(2) else lo
        value = m.group(3)
        for cp in range(lo, hi + 1):
            vo[cp] = value

hits = []
for cp, value in sorted(vo.items()):
    if value not in ("R", "Tr"):
        continue
    if not is_upright(cp):
        continue
    c = chr(cp)
    if c.isspace() or unicodedata.category(c) in ("Cf", "Mn", "Me", "Cc"):
        continue
    hits.append((cp, value))

# Group into ranges.
ranges = []
for cp, value in hits:
    if ranges and ranges[-1][1] == cp - 1 and ranges[-1][2] == value:
        ranges[-1][1] = cp
    else:
        ranges.append([cp, cp, value])

print(f"total codepoints: {len(hits)}; ranges: {len(ranges)}")
for lo, hi, value in ranges:
    sample = " ".join(f"U+{c:04X}" for c in range(lo, min(hi, lo + 3) + 1))
    try:
        names = ", ".join(unicodedata.name(chr(c), "?") for c in range(lo, min(hi, lo + 2) + 1))
    except ValueError:
        names = "?"
    print(f"U+{lo:04X}..U+{hi:04X} {value}  {sample}  {names}")
