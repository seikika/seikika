"""Generate the SDK's runnable connector and portal in a new directory."""

import argparse
from contextlib import suppress
from pathlib import Path


def _init(destination: Path) -> None:
    starter = Path(__file__).parent / "starter"
    files = {
        name: (starter / name).read_bytes() for name in ("connector.py", "seikika.yaml")
    }
    destination.mkdir()
    created = []
    try:
        for name, content in files.items():
            target = destination / name
            with target.open("xb") as output:
                created.append(target)
                output.write(content)
    except BaseException:
        for path in created:
            path.unlink(missing_ok=True)
        # Another process might have added its own files to our new directory.
        with suppress(OSError):
            destination.rmdir()
        raise


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="python -m seikika_connector",
        description="Create a Seikika pull connector.",
    )
    commands = parser.add_subparsers(dest="command", required=True)
    init = commands.add_parser("init", help="create a reader and its portal manifest")
    init.add_argument(
        "directory", type=Path, help="new directory under an existing parent"
    )
    args = parser.parse_args()
    try:
        _init(args.directory)
    except FileExistsError:
        parser.exit(1, f"Destination exists: {args.directory}\n")
    except OSError as error:
        parser.exit(1, f"Could not create connector: {error}\n")
    print(
        f"Created {args.directory / 'connector.py'} and {args.directory / 'seikika.yaml'}."
    )


if __name__ == "__main__":
    main()
