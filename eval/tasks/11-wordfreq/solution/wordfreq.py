import re

WORD = re.compile(r"[A-Za-z0-9']+")
ONLY_APOSTROPHES = "'"


def top_words(text, n):
    if n <= 0:
        return []
    counts = {}
    for word in WORD.findall(text):
        if word.strip(ONLY_APOSTROPHES):
            word = word.lower()
            counts[word] = counts.get(word, 0) + 1
    ranked = sorted(counts.items(), key=lambda item: (-item[1], item[0]))
    return ranked[:n]


def histogram(pairs, width):
    if not pairs:
        return ""
    longest_word = max(len(word) for word, _ in pairs)
    largest = max(count for _, count in pairs)
    lines = []
    for word, count in pairs:
        bar = "#" * max(1, count * width // largest)
        lines.append(f"{word.ljust(longest_word)} {bar} {count}")
    return "\n".join(lines)
