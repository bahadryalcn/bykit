"""Token counter: tiktoken o200k_base when installed, else chars/4 (labelled)."""
import re
import sys

# The path of a saved log is as long as the name of the user and its file name is random, so
# the same output took up to 5 tokens more or less. Count it as for a user named `user`, with
# a name that takes the mean of 23 tokens for its line on Windows.
_LOG = re.compile(r"[^\s\"']*[/\\]bykit[/\\]logs[/\\]bk-[A-Za-z0-9]{6}\.log")
_FOLDER = "C:/Users/user/AppData/Local" if sys.platform == "win32" else "/home/user/.local/state"


def steady(text: str) -> str:
    return _LOG.sub(f"{_FOLDER}/bykit/logs/bk-wv0WEl.log", text)


try:
    import tiktoken

    _enc = tiktoken.get_encoding("o200k_base")

    def count(text: str) -> int:
        return len(_enc.encode(steady(text), disallowed_special=()))

    LABEL = "tiktoken o200k_base"
except Exception:  # missing package or encoding cannot be downloaded offline

    def count(text: str) -> int:
        return (len(steady(text)) + 3) // 4

    LABEL = "chars/4 estimate (tiktoken not available)"
