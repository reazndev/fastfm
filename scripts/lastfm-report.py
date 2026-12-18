"""Summarize the cold and warm HTTP replays and flag growth in known differences."""

import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def summarize(phase, limits):
    report = ROOT / "target" / f"lastfm-{phase}.json"
    if not report.is_file():
        return [f"Missing {phase} replay report"]
    rows = json.loads(report.read_text())
    outcomes = Counter(row["outcome"] for row in rows)
    print(f"| {phase.capitalize()} | {len(rows)} | {outcomes['exact']} | "
          f"{outcomes['ignored']} | {outcomes['failed']} |")
    errors = []
    ids = {row["id"] for row in rows}
    for missing in sorted(limits.keys() - ids):
        errors.append(f"Missing recording for {missing}")
    for row in rows:
        case = row["id"]
        for category, count in row["failing"].items():
            ceiling = limits.get(case, {}).get(category, 0)
            if count > ceiling:
                errors.append(f"{phase} {case} has {count} {category} differences, allowed {ceiling}")
    return errors


def main():
    limits = json.loads((ROOT / "conformance/offline-differences.json").read_text())
    print("## Last.fm compatibility\n")
    print("Offline replay uses 1,000 recorded plays and a local catalogue fixture server. "
          "The full listening histories are separate.\n")
    print("| Cache | Cases | Exact | Existing exceptions | Different |")
    print("| --- | ---: | ---: | ---: | ---: |")
    errors = [error for phase in ("cold", "warm") for error in summarize(phase, limits)]
    for error in errors:
        print(f"\n- {error}")
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
