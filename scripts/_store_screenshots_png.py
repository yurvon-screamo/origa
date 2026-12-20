"""PNG facts for the store screenshot carrier (task #1778).

The harness stamps a ``origa-proof`` tEXt chunk before IEND. Reading it here
lets the validator compare the stamp with the manifest provenance instead of
trusting the manifest alone.
"""

from __future__ import annotations

import hashlib
import json
import struct
import zlib
from pathlib import Path
from typing import Final

PROOF_KEYWORD: Final[str] = "origa-proof"


def png_size(path: Path) -> tuple[int, int]:
    """Pixel dimensions from the PNG header, not from a label."""
    with path.open("rb") as handle:
        header = handle.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"not a PNG file: {path}")
    return struct.unpack(">II", header[16:24])


def strip_proof(data: bytes) -> bytes:
    """PNG bytes without the harness stamp, preserving every other chunk."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG file")
    chunks = [data[:8]]
    offset = 8
    while offset + 12 <= len(data):
        length = struct.unpack(">I", data[offset : offset + 4])[0]
        end = offset + 12 + length
        if end > len(data):
            raise ValueError("truncated PNG chunk")
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        checksum = struct.unpack(">I", data[offset + 8 + length : end])[0]
        if zlib.crc32(data[offset + 4 : offset + 8 + length]) != checksum:
            raise ValueError(f"corrupt PNG chunk {kind!r}")
        separator = payload.find(b"\x00")
        is_proof = (
            kind == b"tEXt"
            and separator >= 0
            and payload[:separator] == PROOF_KEYWORD.encode("latin1")
        )
        if not is_proof:
            chunks.append(data[offset:end])
        if kind == b"IEND":
            break
        offset = end
    return b"".join(chunks)


def pixel_digest(path: Path) -> str:
    """Identity of the pixels: sha256 of the PNG without its proof chunk."""
    return pixel_digest_bytes(path.read_bytes())


def pixel_digest_bytes(data: bytes) -> str:
    """Pixel identity of in-memory PNG bytes (sha256 without the proof chunk)."""
    digest = hashlib.sha256()
    digest.update(strip_proof(data))
    return digest.hexdigest()


EMPTY_DIGEST: Final[str] = hashlib.sha256(b"").hexdigest()


def read_proof(path: Path) -> dict | None:
    """Read the harness stamp from a PNG; a damaged chunk is an error."""
    data = path.read_bytes()
    offset = 8
    while offset + 12 <= len(data):
        length = struct.unpack(">I", data[offset : offset + 4])[0]
        kind = data[offset + 4 : offset + 8]
        chunk = data[offset + 4 : offset + 8 + length]
        checksum = struct.unpack(
            ">I", data[offset + 8 + length : offset + 12 + length]
        )[0]
        if zlib.crc32(chunk) != checksum:
            raise ValueError(f"corrupt PNG chunk {kind!r}: {path}")
        if kind == b"tEXt":
            payload = data[offset + 8 : offset + 8 + length]
            separator = payload.find(b"\x00")
            if separator >= 0 and payload[:separator] == PROOF_KEYWORD.encode("latin1"):
                proof = json.loads(payload[separator + 1 :].decode("utf-8"))
                if (
                    proof.get("schema") != 1
                    or not proof.get("commit")
                    or not proof.get("screen")
                ):
                    raise ValueError(f"invalid proof payload: {path}")
                return proof
        if kind == b"IEND":
            break
        offset += 12 + length
    return None
