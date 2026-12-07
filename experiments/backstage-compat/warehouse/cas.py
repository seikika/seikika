"""A shared, content-addressed warehouse for federation publications (a proof of concept).

Every portal in a federation writes its publication here instead of handing a copy to its parent.
A publication is stored as a Merkle tree of canonical JSON: every object or array whose canonical
form is at least CHUNK bytes becomes a blob keyed by its SHA-256, and its parent holds
{"$cas": "<hash>"} in its place, as git stores trees. A parent that nests a child's publication
therefore stores a reference to blobs the child already wrote, not a second copy.

Three rules keep the federation's guarantees (docs/design/federated-storage.md §3, §6, §7):

- One writer per portal. A portal moves only its own ref, and only forward: the same epoch with a
  lower input version, or the same version with other content, is refused as a rewind, as a
  parent refuses one today. A new epoch is a reset, which federated storage counts and shows.
- Reads follow grants. A principal reads a blob only if it is reachable from a root that was
  granted to it. A parent can only reference what its own grant let it read, so a grandparent's
  reach is the intersection along the path: the child's ceiling, then the parent's audience.
- Only an owner grants. A grant names the portal whose current root it shares, so a portal cannot
  hand out what it does not own.
- Integrity is the address. A reference pins exact bytes, so a reader never has to trust a
  transport, and an unchanged subtree costs no transfer at all.

`$cas` is the reserved key of a reference: a publication may use it only to point at a blob, and a
publication that already contains the key elsewhere (say, a JSON Schema's own `$ref`) is stored
as written, because `$ref` is not reserved. Not modelled: authentication. The caller of publish()
and grant() is trusted to be the portal it names; a real store binds that to the writer's
credential (docs/design/backstage-compatibility.md §5.3).
"""
import hashlib
import json
import sqlite3

CHUNK = 256
REF = "$cas"


def canonical(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


class Refused(Exception):
    pass


class Warehouse:
    def __init__(self, path: str = ":memory:"):
        self.db = sqlite3.connect(path)
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS blob (hash TEXT PRIMARY KEY, body BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS ref (portal TEXT PRIMARY KEY, root TEXT NOT NULL,
                                            epoch TEXT NOT NULL, version INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS edge (parent TEXT, child TEXT, PRIMARY KEY (parent, child));
            CREATE TABLE IF NOT EXISTS grant_ (principal TEXT, root TEXT,
                                               PRIMARY KEY (principal, root));
        """)

    # -- writing ---------------------------------------------------------------------------------
    def _put(self, value, written: list) -> object:
        """Store value's large subtrees; return value with them replaced by refs."""
        if isinstance(value, dict):
            node = {k: self._put(v, written) for k, v in value.items()}
        elif isinstance(value, list):
            node = [self._put(v, written) for v in value]
        else:
            return value
        body = canonical(node)
        if len(body) < CHUNK:
            return node
        digest = hashlib.sha256(body).hexdigest()
        if self.db.execute("INSERT OR IGNORE INTO blob VALUES (?, ?)", (digest, body)).rowcount:
            written.append(len(body))
            for child in _refs(node):
                self.db.execute("INSERT OR IGNORE INTO edge VALUES (?, ?)", (digest, child))
        return {REF: digest}

    def publish(self, portal: str, publication: dict, epoch: str, version: int) -> dict:
        """Write a portal's publication and move its ref forward. Returns the root.

        It returns no count of new blobs: whether a blob was new tells the writer that someone
        else already stored those bytes, an oracle on content it may not read. Measure storage
        with stored_bytes() instead.

        A publication may reference blobs it did not write, such as a child's publication, only
        if the portal may read them: a parent re-publishes what its grant reaches, never more."""
        row = self.db.execute("SELECT root, epoch, version FROM ref WHERE portal = ?",
                              (portal,)).fetchone()
        if row and row[1] == epoch and version < row[2]:
            raise Refused(f"rewound: input version {version} < {row[2]} in epoch {epoch}")
        foreign = set(_refs(publication))
        if foreign:
            allowed = self.reachable(portal)
            missing = foreign - allowed
            if missing:
                raise Refused(f"{portal} references {len(missing)} blob(s) it may not read")
        written: list = []
        top = self._put(publication, written)
        if not (isinstance(top, dict) and set(top) == {REF}):
            # A publication smaller than one chunk is still stored whole, under its own hash.
            body = canonical(top)
            digest = hashlib.sha256(body).hexdigest()
            if self.db.execute("INSERT OR IGNORE INTO blob VALUES (?, ?)", (digest, body)).rowcount:
                written.append(len(body))
                for child in _refs(top):
                    self.db.execute("INSERT OR IGNORE INTO edge VALUES (?, ?)", (digest, child))
            top = {REF: digest}
        if row and row[1] == epoch and version == row[2] and top[REF] != row[0]:
            self.db.rollback()
            raise Refused(f"rewound: other content at input version {version} in epoch {epoch}")
        self.db.execute("INSERT OR REPLACE INTO ref VALUES (?, ?, ?, ?)",
                        (portal, top[REF], epoch, version))
        self.db.commit()
        return {"root": top[REF]}

    def grant(self, principal: str, root: str, by: str) -> None:
        """Portal `by`, which owns root (its current publication), lets principal read it and
        everything it references."""
        owned = self.db.execute("SELECT root FROM ref WHERE portal = ?", (by,)).fetchone()
        if not owned or owned[0] != root:
            raise Refused(f"{by} does not own {root[:12]}")
        self.db.execute("INSERT OR IGNORE INTO grant_ VALUES (?, ?)", (principal, root))
        self.db.commit()

    # -- reading ---------------------------------------------------------------------------------
    def root(self, portal: str) -> str:
        return self.db.execute("SELECT root FROM ref WHERE portal = ?", (portal,)).fetchone()[0]

    def reachable(self, principal: str) -> set:
        roots = [r for (r,) in self.db.execute("SELECT root FROM grant_ WHERE principal = ?",
                                               (principal,))]
        seen, todo = set(), list(roots)
        while todo:
            h = todo.pop()
            if h in seen:
                continue
            seen.add(h)
            todo.extend(c for (c,) in self.db.execute("SELECT child FROM edge WHERE parent = ?", (h,)))
        return seen

    def read(self, principal: str, digest: str, _allowed: set | None = None):
        """Reassemble a tree the principal may read. A hash it was not granted is refused even if
        the principal knows it: knowing an address is not a capability."""
        allowed = _allowed if _allowed is not None else self.reachable(principal)
        if digest not in allowed:
            raise Refused(f"{principal} may not read {digest[:12]}")
        body = self.db.execute("SELECT body FROM blob WHERE hash = ?", (digest,)).fetchone()[0]
        return self._resolve(json.loads(body), principal, allowed)

    def _resolve(self, node, principal, allowed):
        if isinstance(node, dict):
            if set(node) == {REF}:
                return self.read(principal, node[REF], allowed)
            return {k: self._resolve(v, principal, allowed) for k, v in node.items()}
        if isinstance(node, list):
            return [self._resolve(v, principal, allowed) for v in node]
        return node

    def stored_bytes(self) -> int:
        return self.db.execute("SELECT COALESCE(SUM(LENGTH(body)), 0) FROM blob").fetchone()[0]


def _refs(node):
    if isinstance(node, dict):
        if set(node) == {REF}:
            yield node[REF]
        else:
            for v in node.values():
                yield from _refs(v)
    elif isinstance(node, list):
        for v in node:
            yield from _refs(v)
