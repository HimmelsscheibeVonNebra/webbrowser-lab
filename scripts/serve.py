#!/usr/bin/env python3
"""로컬 확인용 정적 서버 — 사이트 루트(scripts/ 의 상위)를 문서 루트로 서빙한다.

    python3 scripts/serve.py [포트]        # 기본 8000 → http://127.0.0.1:8000/

`file://` 로 열면 브라우저가 WASM과 이미지를 읽지 못하므로 반드시 이 서버나
`python3 -m http.server` 로 연다. 일반 http.server 와 다른 점:

  · HTTP Range(206) 지원       — v86가 디스크·CD 이미지를 잘라 받는다 (GitHub Pages도 지원)
  · Cache-Control: no-store    — 이미지를 바꾼 뒤 오래된 캐시가 섞이지 않는다
  · .wasm/.mjs/.json 형식       — 브라우저가 WebAssembly 스트리밍 컴파일을 쓴다
"""

import os
import re
import sys
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RANGE_RE = re.compile(r"bytes=(\d*)-(\d*)$")


class Handler(SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    extensions_map = {
        **SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".mjs": "text/javascript",
        ".js": "text/javascript",
        ".json": "application/json",
        ".rs": "text/plain; charset=utf-8",
        ".c": "text/plain; charset=utf-8",
        ".h": "text/plain; charset=utf-8",
    }

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)

    def translate_path(self, path):
        path = unquote(path.split("?", 1)[0].split("#", 1)[0])
        rel = os.path.normpath(path).lstrip("/\\")
        return os.path.join(ROOT, rel)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        self.send_header("Accept-Ranges", "bytes")
        super().end_headers()

    def log_message(self, fmt, *args):
        if os.environ.get("QUIET"):
            return
        super().log_message(fmt, *args)

    def send_head(self):
        rng = self.headers.get("Range")
        if not rng:
            return super().send_head()
        m = RANGE_RE.match(rng.strip())
        target = self.translate_path(self.path)
        if not m or not os.path.isfile(target):
            self.send_error(416, "Requested Range Not Satisfiable")
            return None
        size = os.path.getsize(target)
        start = int(m.group(1) or 0)
        end = min(int(m.group(2) or size - 1), size - 1)
        if start > end:
            self.send_error(416, "Requested Range Not Satisfiable")
            return None
        f = open(target, "rb")
        f.seek(start)
        self.send_response(206)
        self.send_header("Content-Type", self.guess_type(target))
        self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.send_header("Content-Length", str(end - start + 1))
        self.end_headers()
        return _Slice(f, end - start + 1)


class _Slice:
    """Range 응답용 최소 파일 래퍼 — copyfileobj 호환."""

    def __init__(self, f, length):
        self.f, self.length = f, length

    def read(self, n=65536):
        return self.f.read(min(n, max(0, self.length)))

    def close(self):
        self.f.close()


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8000
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    print(f"http://127.0.0.1:{port}/  (문서 루트: {ROOT})")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
