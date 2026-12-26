#!/usr/bin/env python3
"""Measure the preview round trip: Rust sends source, the Swift host answers
with a real SwiftUI frame. Reports the time from send to a complete frame.

Usage: python3 tools/bench_preview.py [--iterations N] [--host PATH]
"""
import argparse
import os
import socket
import statistics
import struct
import subprocess
import sys
import tempfile
import time

BASE = """import SwiftUI

struct ContentView: View {
    @State private var count = 0

    var body: some View {
        VStack(spacing: 16) {
            Text("Swift Studio")
                .font(.largeTitle)
                .bold()
            Text("Value: \\(count)")
                .foregroundStyle(.secondary)
            HStack(spacing: 12) {
                Button("-") { count -= 1 }
                Button("+") { count += 1 }
            }
            .padding(12)
        }
        .padding(24)
    }
}
"""

WIDTH, HEIGHT = 786, 1704


def request(source, seq):
    import json

    payload = json.dumps(
        {
            "source": source,
            "width": WIDTH,
            "height": HEIGHT,
            "scale": 2.0,
            "dark": False,
            "id": seq,
        }
    ).encode()
    return struct.pack("<I", len(payload)) + payload


def read_exact(sock, count):
    chunks = []
    got = 0
    while got < count:
        chunk = sock.recv(count - got)
        if not chunk:
            raise EOFError
        chunks.append(chunk)
        got += len(chunk)
    return b"".join(chunks)


def read_message(sock):
    length = struct.unpack("<I", read_exact(sock, 4))[0]
    return read_exact(sock, length)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--iterations", type=int, default=20)
    parser.add_argument(
        "--host",
        default="swift/PreviewHost/.build/release/PreviewHost",
    )
    args = parser.parse_args()

    if not os.path.isfile(args.host):
        print(f"host not found: {args.host}", file=sys.stderr)
        return 1

    path = os.path.join(tempfile.gettempdir(), f"ss-bench-{os.getpid()}.sock")
    if os.path.exists(path):
        os.unlink(path)
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(path)
    server.listen(1)

    started = time.time()
    proc = subprocess.Popen(
        [args.host, "--socket", path],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    server.settimeout(10)
    conn, _ = server.accept()
    conn.settimeout(30)
    hello = read_message(conn)
    connect_ms = (time.time() - started) * 1000

    times = []
    statuses = []
    for i in range(args.iterations):
        # one keystroke per iteration: the text grows by one character
        source = BASE.replace("Value: \\(count)", "Value: \\(count)" + "!" * i)
        conn.sendall(request(source, i + 1))
        sent = time.time()
        while True:
            message = read_message(conn)
            kind = message[0]
            if kind == 1:
                times.append((time.time() - sent) * 1000)
                break
            if kind == 2:
                statuses.append(message[1:].decode())

    rss = subprocess.run(
        ["ps", "-o", "rss=", "-p", str(proc.pid)], capture_output=True, text=True
    ).stdout.strip()
    cpu = subprocess.run(
        ["ps", "-o", "pcpu=", "-p", str(proc.pid)], capture_output=True, text=True
    ).stdout.strip()

    conn.close()
    proc.terminate()
    os.unlink(path)

    times.sort()
    print(f"host connect: {connect_ms:.0f} ms")
    print(f"first frame:  {times[0]:.0f} ms")
    print(f"median:       {statistics.median(times):.0f} ms")
    print(f"p90:          {times[int(len(times) * 0.9) - 1]:.0f} ms")
    print(f"max:          {times[-1]:.0f} ms")
    print(f"frames:       {len(times)}")
    print(f"host rss:     {int(rss) // 1024} MB, cpu {cpu}%")
    if statuses:
        print(f"last status:  {statuses[-1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
