# SPDX-License-Identifier: GPL-3.0-or-later

"""Packages the binary of a build with the files of the project.

The script is called by the release workflow, once per target of the matrix.
It stages the binary and the files that travel with it (the licence, the
readme and the changelog), and it writes an archive of the stage under the
directory of the artifacts.
"""

import argparse
import pathlib
import shutil
import tarfile
import zipfile

# The files of the project that travel with the binary.
DEFAULT_FILES = ["LICENSE", "README.md", "CHANGELOG.md", "CITATION.cff"]


def archive_of(stage: pathlib.Path, out: pathlib.Path, kind: str) -> pathlib.Path:
    """Builds the archive of the stage and returns its path."""
    name = f"ruiver-{stage.name}"
    if kind == "zip":
        archive = out / f"{name}.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zip_file:
            for path in sorted(stage.rglob("*")):
                zip_file.write(path, pathlib.Path(name) / path.relative_to(stage))
    else:
        archive = out / f"{name}.tar.gz"
        with tarfile.open(archive, "w:gz") as tar_file:
            tar_file.add(stage, arcname=name)
    return archive


def main() -> int:
    """Stages the binary and writes the archive of the target."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, help="the target of the build")
    parser.add_argument("--binary", required=True, help="the binary of the build")
    parser.add_argument("--kind", default="tar.gz", choices=["tar.gz", "zip"])
    parser.add_argument("--out", default="dist", help="the directory of the artifacts")
    parser.add_argument("--files", nargs="*", default=DEFAULT_FILES)
    arguments = parser.parse_args()

    root = pathlib.Path(__file__).resolve().parent.parent
    out = root / arguments.out
    stage = out / "stage" / arguments.target
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    binary = pathlib.Path(arguments.binary)
    shutil.copy2(binary, stage / binary.name)
    for name in arguments.files:
        shutil.copy2(root / name, stage / name)

    archive = archive_of(stage, out, arguments.kind)
    print(archive)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
