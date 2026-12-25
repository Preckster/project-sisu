# Copyright (c) Preck.Dev
import sys
from pathlib import Path

path, old, new = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
text = path.read_text()
if text.count(old) != 1:
    sys.exit(f"{text.count(old)} places for {old!r}")
path.write_text(text.replace(old, new))
