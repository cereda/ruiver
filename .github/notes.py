# SPDX-License-Identifier: GPL-3.0-or-later

"""Extracts the notes of a release from the changelog.

The script is called by the release workflow with the tag of the release, and
it writes the section of the changelog that belongs to the version of the
tag. The notes of the release and the changelog are therefore the same
text, and they cannot drift apart.
"""

import pathlib
import re
import sys

# The pattern of a release of the changelog: its heading and its body.
#
# The body of a release ends at the heading of the next one, at the link
# definitions of the bottom of the file, or at the end of the file.  The
# link definitions have to stop it: the last release of the changelog is
# followed by them, and they are not part of any release.
RELEASE = re.compile(
    r"^## \[(?P<version>[^\]]+)\][^\n]*\n(?P<body>.*?)"
    r"(?=^## \[|^\[[^\]]+\]:|\Z)",
    re.MULTILINE | re.DOTALL,
)


def main() -> int:
    """Writes the notes of the release on the standard output."""
    if len(sys.argv) != 2:
        print("usage: notes.py <version>", file=sys.stderr)
        return 2

    version = sys.argv[1].removeprefix("v")
    root = pathlib.Path(__file__).resolve().parent.parent
    changelog = (root / "CHANGELOG.md").read_text()

    for release in RELEASE.finditer(changelog):
        if release.group("version") == version:
            print(release.group("body").strip())
            print()
            return 0

    print(f"the changelog has no release for the version {version}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
