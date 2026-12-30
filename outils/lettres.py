"""Prepare un mot pour les shaders : python outils/lettres.py "CE SOIR" -> arguments de phrase()."""
import sys

ORDER = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'.&!?/:()+,"
for text in sys.argv[1:]:
    words = [0] * 4
    for i, letter in enumerate(text.upper()[:20]):
        words[i // 5] |= ORDER.index(letter) << (6 * (i % 5))
    print(text, "->", "vec4u(%s), %d" % (", ".join(f"0x{w:x}u" for w in words), len(text)))
