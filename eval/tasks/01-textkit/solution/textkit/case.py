SMALL_WORDS = frozenset("a an and as at but by for in nor of on or the to".split())


def capitalise_parts(word):
    return "-".join(part[:1].upper() + part[1:].lower() for part in word.split("-"))


def title_case(text):
    words = text.split(" ")
    filled = [index for index, word in enumerate(words) if word]
    edges = {filled[0], filled[-1]} if filled else set()
    result = []
    for index, word in enumerate(words):
        if not word:
            result.append(word)
        elif len(word) > 1 and word.isupper():
            result.append(word)
        elif word.lower() in SMALL_WORDS and index not in edges:
            result.append(word.lower())
        else:
            result.append(capitalise_parts(word))
    return " ".join(result)
