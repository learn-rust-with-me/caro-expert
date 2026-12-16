"""Internal evidence only. Exercise an adjacent plain-text copy in a temporary folder."""
import hashlib
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

PIN = "7bb92a19f8f5485713f6e96a8331289b3aae49e8e44e7cad58b567e03be16d76"


def check(raw):
    if hashlib.sha256(raw).hexdigest() != PIN:
        raise ValueError("expected original Cantarell COPYING with original line endings")
    text = raw.decode("utf-8")
    required = ("Understanding Limited", "Jakub Steiner", "SIL OPEN FONT LICENSE Version 1.1",
                "PERMISSION & CONDITIONS", "TERMINATION", "DISCLAIMER")
    if not all(s in text for s in required):
        raise ValueError("missing notice sections")
    return len(text.splitlines())


def exercise(raw):
    lines = check(raw)
    with TemporaryDirectory() as folder:
        path = Path(folder) / "THIRD-PARTY-NOTICES" / "Cantarell-OFL-1.1.txt"
        path.parent.mkdir()
        path.write_bytes(raw)
        if check(path.read_bytes()) != lines or path.read_bytes() != raw:
            raise ValueError("round trip")
        for invalid in (raw[:-1], bytes([raw[0] ^ 1])+raw[1:]):
            try:
                check(invalid)
            except ValueError:
                continue
            raise ValueError("changed terms accepted")
    return dict(bytes=len(raw), sha256=PIN, utf8_lines=lines, negative_controls=2,
                offline_text_roundtrip="PASS", original_package_modified=False,
                actual_delivery="NOT_ESTABLISHED", user_accessibility_test="NOT_RUN",
                distribution="BLOCKED")


if __name__ == "__main__":
    import json
    print(json.dumps(exercise(Path(sys.argv[1]).read_bytes()), indent=2))
