import re
import unicodedata

SEPARATOR = "-"
NOT_SLUG = re.compile(r"[^a-z0-9]+")


def slugify(text, max_length=None):
    ascii_text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode("ascii")
    slug = NOT_SLUG.sub(SEPARATOR, ascii_text.lower()).strip(SEPARATOR)
    if max_length is None or len(slug) <= max_length:
        return slug
    cut = slug[:max_length]
    if slug[max_length] != SEPARATOR and SEPARATOR in cut:
        cut = cut[: cut.rindex(SEPARATOR)]
    return cut.strip(SEPARATOR)
