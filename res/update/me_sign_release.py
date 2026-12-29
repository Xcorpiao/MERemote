"""Offline ME release signer. Requires Python cryptography; never upload the private key."""
import argparse
import hashlib
import json
import re
from pathlib import Path
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

def generate(path):
    key = Ed25519PrivateKey.generate()
    with path.open("xb") as f:
        f.write(key.private_bytes(serialization.Encoding.PEM,
                                  serialization.PrivateFormat.PKCS8,
                                  serialization.NoEncryption()))
    print("ME_UPDATE_PUBLIC_KEY=" + key.public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw).hex())

def sign(key_path, version, notes, directory):
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        raise ValueError("Expected stable ME version, e.g. 0.8.0")
    key = serialization.load_pem_private_key(key_path.read_bytes(), password=None)
    if not isinstance(key, Ed25519PrivateKey):
        raise ValueError("Expected Ed25519 private key")
    changelog = notes.read_text(encoding="utf-8")
    if len(changelog.encode()) > 8000:
        raise ValueError("Release notes too long")
    artifacts = []
    for ext in ("msi", "exe"):
        name = f"ME-Remote-v{version}-x86_64.{ext}"
        file = directory / name
        size = file.stat().st_size
        if not 0 < size <= 512 * 1024 * 1024:
            raise ValueError(f"Invalid package size: {name}")
        with file.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        artifacts.append({"name":name, "size":size, "sha256":digest})
    metadata = json.dumps({"schema":1,"version":version,"notes":changelog,
                           "artifacts":artifacts}, ensure_ascii=False,
                          separators=(",", ":")).encode("utf-8")
    (directory / "me-update.json").write_bytes(metadata)
    (directory / "me-update.json.sig").write_text(key.sign(metadata).hex(), encoding="ascii")
    print("Signed release metadata created. No files were published.")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    gen = sub.add_parser("generate")
    gen.add_argument("key", type=Path)
    sig = sub.add_parser("sign")
    sig.add_argument("key", type=Path)
    sig.add_argument("version")
    sig.add_argument("notes", type=Path)
    sig.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.command == "generate":
        generate(args.key)
    else:
        sign(args.key, args.version, args.notes, args.directory)
