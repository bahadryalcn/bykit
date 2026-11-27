"""Token counter: tiktoken o200k_base when installed, else chars/4 (labelled)."""
try:
    import tiktoken

    _enc = tiktoken.get_encoding("o200k_base")

    def count(text: str) -> int:
        return len(_enc.encode(text, disallowed_special=()))

    LABEL = "tiktoken o200k_base"
except Exception:  # missing package or encoding cannot be downloaded offline

    def count(text: str) -> int:
        return (len(text) + 3) // 4

    LABEL = "chars/4 estimate (tiktoken not available)"
