"""Exercise macOS Now Playing with a delayed local image and a real request callback."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import threading
import time


class Images(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        root = self.server.root
        barrier = {"/late.jpg": ("loading", "continue", "delivered"),
                   "/detach.jpg": ("detaching", "done", "detached")}.get(self.path)
        if barrier:
            (root / barrier[0]).touch()
            until = time.monotonic() + 10
            while not (root / barrier[1]).exists():
                if time.monotonic() > until:
                    self.send_error(408)
                    return
                time.sleep(.01)
        if self.path == "/invalid.jpg":
            data = b"invalid"
        else:
            data = (root / ("late.jpg" if barrier else "current.jpg")).read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
        if barrier:
            (root / barrier[2]).touch()
        elif self.path == "/invalid.jpg":
            (root / "invalid").touch()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--deps", type=Path, default=Path("target/debug/deps"))
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True)
    here = Path(__file__).resolve().parent
    flags = []
    if args.deps.parent.name == "release":
        flags.extend(["-C", "lto=fat", "-C", "codegen-units=1", "-C", "opt-level=3"])
    for name in ("objc", "souvlaki"):
        library = max(args.deps.glob(f"lib{name}-*.rlib"), key=lambda path: path.stat().st_mtime)
        flags.extend(["--extern", f"{name}={library}"])
    subprocess.run(["rustc", "--edition", "2021", str(here / "artwork.rs"), "-L", f"dependency={args.deps}",
                    *flags, "-l", "framework=AppKit", "-o", str(root / "native")], check=True)
    subprocess.run(["swiftc", "-O", str(here.parent / "phase1/covers.swift"), "-o", str(root / "draw")], check=True)
    subprocess.run([str(root / "draw"), str(root), "late"], check=True)
    subprocess.run([str(root / "draw"), str(root), "--large", "unused", "current"], check=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), Images) as server:
        server.root = root
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            subprocess.run([str(root / "native"), str(root), f"http://127.0.0.1:{server.server_port}"],
                           timeout=40, check=True)
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
