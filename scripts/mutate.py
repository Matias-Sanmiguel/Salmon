"""Bounded parser smoke test. Run after cargo build --release."""
import random
import subprocess
import tempfile
from collections import Counter
from pathlib import Path

rng = random.Random(2712)
samples = [p.read_text(encoding="utf8") for p in sorted(Path("examples").glob("*.salmon"))]
changes = ["", "ε", "🙂", "\x00", "\r\n", "=", "]", "[", ":", '"', "eps", "//", "\ufeff"]
counts = Counter()
with tempfile.TemporaryDirectory() as directory:
    path = Path(directory) / "model.salmon"
    for i in range(1000):
        source = rng.choice(samples)
        for _ in range(rng.randrange(1, 7)):
            j = rng.randrange(len(source) + 1)
            source = source[:j] + rng.choice(changes) + source[j + rng.randrange(4):]
        path.write_bytes(source.encode())
        result = subprocess.run(
            [str(Path("target/release/salmon").resolve()), "check", path],
            capture_output=True, timeout=2,
        )
        assert result.returncode in (0, 1) and b"panicked" not in result.stderr, (i, source, result)
        counts[result.returncode] += 1
print(counts)
