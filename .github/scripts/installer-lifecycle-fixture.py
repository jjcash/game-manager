# SPDX-License-Identifier: GPL-3.0-or-later
"""Seed and audit the synthetic database created by the installed application."""

from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import struct
import sys
import zlib


GAME = "1" * 32
ASSET = "2" * 32
MARKER = b"game-manager-restore-v1\n"
TITLE = "Installer lifecycle fixture"


def same(actual, expected, label):
    if actual != expected:
        raise RuntimeError(label)


def png_chunk(kind, value):
    return struct.pack(">I", len(value)) + kind + value + struct.pack(
        ">I", zlib.crc32(kind + value)
    )


def png():
    return (b"\x89PNG\r\n\x1a\n"
            + png_chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
            + png_chunk(b"IDAT", zlib.compress(b"\x00\x20\x80\xc0"))
            + png_chunk(b"IEND", b""))


def fingerprint(value):
    result = 0xCBF29CE484222325
    for byte in value:
        result = ((result ^ byte) * 0x100000001B3) & ((1 << 64) - 1)
    return f"{result:016x}"


def check_database(conn):
    same(conn.execute("PRAGMA quick_check").fetchall(), [("ok",)], "SQLite integrity")
    same(conn.execute("PRAGMA foreign_key_check").fetchall(), [], "SQLite foreign keys")
    same(conn.execute("SELECT purpose FROM database_metadata").fetchall(),
         [("application",)], "Database purpose")
    same(conn.execute("SELECT max(version) FROM _sqlx_migrations WHERE success").fetchone(),
         (5,), "Unexpected library schema")


def seed(database, original, recovery, roaming, sentinel):
    image = png()
    with closing(sqlite3.connect(database.as_uri() + "?mode=rw", uri=True)) as conn:
        check_database(conn)
        same(conn.execute("SELECT count(*) FROM games").fetchone(), (0,), "Database not empty")
        conn.execute("PRAGMA foreign_keys=ON")
        with conn:
            conn.execute("""INSERT INTO games
                (id,title,sort_title,favorite,created_at_ms,updated_at_ms,origin)
                VALUES(?,?,?,1,1,1,'manual')""", (GAME, TITLE, TITLE.lower()))
            conn.execute("INSERT INTO game_field_overrides VALUES (?, 'title', ?)", (GAME, TITLE))
            conn.execute("INSERT INTO library_sources VALUES ('fixture','manual','Fixture')")
            conn.execute("""INSERT INTO library_entries
                (id,game_id,source_id,added_at_ms) VALUES ('fixture',?,'fixture',1)""", (GAME,))
            conn.execute("INSERT INTO artwork_assets VALUES (?,'png',?,1,1,?)",
                         (ASSET, len(image), fingerprint(image)))
            conn.execute("INSERT INTO game_artwork VALUES (?,?)", (GAME, ASSET))
        recovery.mkdir()
        with closing(sqlite3.connect(recovery / "previous.sqlite3")) as previous:
            conn.backup(previous)
    original.parent.mkdir(parents=True, exist_ok=True)
    roaming.parent.mkdir()
    blobs = {original: image, recovery / "prepared": MARKER, recovery / "completed": MARKER,
             database.with_suffix(".sqlite3.restore-last"): recovery.name.encode("ascii"),
             roaming: b"synthetic per-user retention marker\n",
             sentinel: b"inert external game fixture\n"}
    for path, content in blobs.items():
        with path.open("xb") as target:
            target.write(content)


def verify(database, original, recovery, roaming, sentinel):
    for snapshot in (database, recovery / "previous.sqlite3"):
        with closing(sqlite3.connect(snapshot.as_uri() + "?mode=ro", uri=True)) as conn:
            check_database(conn)
            rows = conn.execute("""SELECT g.id,g.title,g.favorite,g.origin,o.value,a.id,a.fingerprint
                FROM games g JOIN library_entries e ON e.game_id=g.id
                JOIN game_field_overrides o ON o.game_id=g.id AND o.field='title'
                JOIN game_artwork ga ON ga.game_id=g.id JOIN artwork_assets a ON a.id=ga.asset_id""").fetchall()
            same(rows, [(GAME, TITLE, 1, "manual", TITLE, ASSET, fingerprint(png()))], "Synthetic library graph")
            same(conn.execute("SELECT count(*) FROM games").fetchone(), (1,), "Unexpected games")
    proofs = {"artwork": original, "recovery": recovery / "previous.sqlite3",
              "recovery_prepared": recovery / "prepared", "recovery_completed": recovery / "completed",
              "recovery_pointer": database.with_suffix(".sqlite3.restore-last"),
              "roaming": roaming, "external": sentinel}
    result = {label: sha256(path.read_bytes()).hexdigest() for label, path in proofs.items()}
    same(result["artwork"], sha256(png()).hexdigest(), "Artwork original")
    if database.with_suffix(".sqlite3.restore-pending").exists():
        raise RuntimeError("Unexpected pending restore")
    print(json.dumps(result, sort_keys=True))


def main():
    action, root_arg, roaming_arg, game_arg = sys.argv[1:]
    root = Path(root_arg)
    database = root / "database/library.sqlite3"
    original = database.parent / "artwork/originals" / f"{ASSET}.img"
    recovery = database.parent / "gm-restore-installer-ci"
    roaming = Path(roaming_arg) / "retained.txt"
    sentinel = Path(game_arg)
    if action == "seed":
        seed(database, original, recovery, roaming, sentinel)
    elif action == "verify":
        verify(database, original, recovery, roaming, sentinel)
    elif action == "initialized":
        with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as conn:
            check_database(conn)
    else:
        raise ValueError("Unknown fixture action")


if __name__ == "__main__":
    main()
