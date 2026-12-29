#!/usr/bin/env python3
"""Transliterate Devanagari in dictated text to Roman Hinglish.

Reads stdin, writes stdout. Non-Devanagari text (English, punctuation,
digits) passes through unchanged, so English dictation is unaffected.
On any error the original input is echoed back unchanged.
"""
import re
import sys

CONS = {
    "क": "k", "ख": "kh", "ग": "g", "घ": "gh", "ङ": "ng",
    "च": "ch", "छ": "chh", "ज": "j", "झ": "jh", "ञ": "ny",
    "ट": "t", "ठ": "th", "ड": "d", "ढ": "dh", "ण": "n",
    "त": "t", "थ": "th", "द": "d", "ध": "dh", "न": "n",
    "प": "p", "फ": "ph", "ब": "b", "भ": "bh", "म": "m",
    "य": "y", "र": "r", "ल": "l", "व": "w", "श": "sh",
    "ष": "sh", "स": "s", "ह": "h",
}
NUKTA_MAP = {"फ": "f", "ज": "z", "क": "q", "ग": "g", "ड": "d", "ढ": "dh"}
IND_VOWEL = {  # char: (roman, is_long_aa)
    "अ": ("a", False), "आ": ("a", True), "इ": ("i", False), "ई": ("i", False),
    "उ": ("u", False), "ऊ": ("u", False), "ऋ": ("ri", False),
    "ए": ("e", False), "ऐ": ("ai", False), "ओ": ("o", False), "औ": ("au", False),
}
MATRA = {  # char: (roman, is_long_aa)
    "ा": ("a", True), "ि": ("i", False), "ी": ("i", False),
    "ु": ("u", False), "ू": ("u", False), "ृ": ("ri", False),
    "े": ("e", False), "ै": ("ai", False), "ो": ("o", False), "ौ": ("au", False),
}
# English loanwords Whisper writes in Devanagari: prefer the English spelling.
EXCEPTIONS = {
    "फ़ाइल": "file", "फाइल": "file", "मीटिंग": "meeting", "समरी": "summary",
    "रिपोर्ट": "report", "शेड्यूल": "schedule", "टाइम": "time", "नोट्स": "notes",
    "प्लीज़": "please", "प्लिज": "please",
    "ईमेल": "email", "डेटा": "data", "सिस्टम": "system",
    "कंप्यूटर": "computer", "कम्प्यूटर": "computer", "फ़ोन": "phone",
    "फोन": "phone", "मोबाइल": "mobile", "ऑफिस": "office",
    "लैपटॉप": "laptop", "प्रोजेक्ट": "project", "डॉक्यूमेंट": "document",
    "अपॉइंटमेंट": "appointment", "इंटरनेट": "internet", "वेबसाइट": "website",
    "गूगल": "Google", "यूट्यूब": "YouTube", "व्हाट्सएप": "WhatsApp",
    "कैलेंडर": "calendar", "प्रेजेंटेशन": "presentation", "डेडलाइन": "deadline",
}
HALANT = "्"
NUKTA = "़"
SIGNS = {"ं", "ँ", "ः"}  # anusvara, chandrabindu, visarga


def parse_word(word):
    """Split a Devanagari word into syllables.

    Each syllable: [onset(list[str]), vowel(str), inherent(bool),
    nasal(bool), visarga(bool), long_aa(bool)]
    """
    syllables = []
    i, n = 0, len(word)
    while i < n:
        ch = word[i]
        if ch in IND_VOWEL:
            roman, long_aa = IND_VOWEL[ch]
            onset = []
            # ए/ऐ after a consonant syllable take a y-glide: लिए liye, दिए diye
            if ch in ("ए", "ऐ") and syllables:
                onset = ["y"]
            syllables.append([onset, roman, False, False, False, long_aa])
            i += 1
        elif ch in CONS:
            onset = []
            while i < n and word[i] in CONS:
                base = word[i]
                i += 1
                if i < n and word[i] == NUKTA:
                    onset.append(NUKTA_MAP.get(base, CONS[base]))
                    i += 1
                else:
                    onset.append(CONS[base])
                if i < n and word[i] == HALANT:
                    i += 1
                    continue
                break
            vowel, inherent, long_aa = "a", True, False
            if i < n and word[i] in MATRA:
                vowel, long_aa = MATRA[word[i]]
                inherent = False
                i += 1
            elif i < n and word[i] == "ॢ":
                vowel, inherent = "ri", False
                i += 1
            syllables.append([onset, vowel, inherent, False, False, long_aa])
        else:
            i += 1  # stray combining marks: skip
            continue
        while i < n and word[i] in SIGNS:
            if word[i] == "ः":
                syllables[-1][4] = True
            else:
                syllables[-1][3] = True
            i += 1
    return syllables


def render_word(word):
    if word in EXCEPTIONS:
        return EXCEPTIONS[word]
    syl = parse_word(word)
    if not syl:
        return word
    count = len(syl)
    drop = [False] * count
    # Word-final inherent schwa always drops: kal, yah, kitab, subah (=su-ba-h).
    if syl[-1][2]:
        drop[count - 1] = True
    # Medial schwa drops between single-consonant onsets (samajh, aadmi,
    # pahla), but never next to another dropped schwa: subah keeps its
    # medial vowel because the final one dropped, and vice versa.
    for idx in range(1, count - 1):
        onset, _, inherent, _, _, _ = syl[idx]
        if not inherent or len(onset) != 1 or len(syl[idx + 1][0]) != 1:
            continue
        if drop[idx - 1] or drop[idx + 1]:
            continue
        drop[idx] = True
    out = []
    for idx, (onset, vowel, _inherent, nasal, visarga, long_aa) in enumerate(syl):
        out.append("".join(onset))
        if not drop[idx]:
            # Long aa is written "aa" word-initially (yaad, aaj, aapka) but
            # plain "a" elsewhere in the first syllable (ka, bhai, khana).
            keep_aa = (
                long_aa and idx == 0
                and (not onset or (count > 1 and syl[1][2]))
            )
            out.append("aa" if keep_aa else vowel)
        if visarga:
            out.append("h")
        if nasal:
            if idx == count - 1:
                out.append("in" if vowel == "e" and not drop[idx] else "n")
            else:
                nxt = syl[idx + 1][0]
                first = nxt[0] if nxt else ""
                out.append("m" if first in {"p", "ph", "f", "b", "bh", "m", "w"} else "n")
    return "".join(out)


DEV_RE = re.compile(r"[ऀ-ॿ]+")
DIGITS = {chr(0x966 + d): str(d) for d in range(10)}


def transliterate(text):
    def repl(m):
        token = m.group(0)
        token = "".join(DIGITS.get(c, c) for c in token)
        token = token.replace("।", ".").replace("॥", ".")
        if not re.search(r"[ऀ-ॿ]", token.replace(".", "")):
            return token
        return render_word(token)
    return DEV_RE.sub(repl, text)


def main():
    data = sys.stdin.read()
    try:
        sys.stdout.write(transliterate(data))
    except Exception:
        sys.stdout.write(data)


if __name__ == "__main__":
    main()
