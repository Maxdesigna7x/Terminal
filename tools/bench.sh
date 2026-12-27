#!/usr/bin/env bash
set -euo pipefail

# Reproducible benchmark suite for Terminal:
# 1. Headless poll micro-benchmarks (comm_of / cwd_of)
# 2. Startup latency to first painted frame (`term --bench`, N rounds)
# 3. Output throughput (`seq 1 200000`) and idle memory (RSS / PSS)
#
# Usage:
#   ./tools/bench.sh [--rounds 7] [--csv results.csv]

ROUNDS=7
CSV_OUT=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --rounds) ROUNDS="$2"; shift 2 ;;
    --csv) CSV_OUT="$2"; shift 2 ;;
    *) echo "Uso: $0 [--rounds N] [--csv archivo.csv]" >&2; exit 2 ;;
  esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> Compilando release..."
cargo build --release --locked

BIN="$ROOT/target/release/term"

echo ""
echo "==> 1. Micro-benchmarks headless (poll de /proc cada 250 ms)"
cargo test --release --locked bench_poll_helpers -- --ignored --nocapture

if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
  echo ""
  echo "Sin sesión gráfica (DISPLAY/WAYLAND_DISPLAY no definidos): omitiendo arranque visual y RSS."
  exit 0
fi

echo ""
echo "==> 2. Arranque hasta primer frame pintado ($ROUNDS rondas)"
mapfile -t TIMES < <(
  for _ in $(seq 1 "$ROUNDS"); do
    "$BIN" --bench
  done
)

python3 - "$CSV_OUT" "${TIMES[@]}" <<'PY'
import statistics, sys

csv_out = sys.argv[1]
vals = [float(x) for x in sys.argv[2:]]
vals_sorted = sorted(vals)
p95_idx = min(len(vals_sorted) - 1, max(0, int(round(0.95 * (len(vals_sorted) - 1)))))
print(f"Rondas ({len(vals)}): {', '.join(f'{v:.2f} ms' for v in vals)}")
print(f"Min: {vals_sorted[0]:.2f} ms | Mediana: {statistics.median(vals):.2f} ms | Promedio: {statistics.mean(vals):.2f} ms | p95: {vals_sorted[p95_idx]:.2f} ms")
if csv_out:
    with open(csv_out, "w", encoding="utf-8") as f:
        f.write("ronda,startup_ms\n")
        for i, v in enumerate(vals, 1):
            f.write(f"{i},{v:.2f}\n")
    print(f"CSV guardado en {csv_out}")
PY

echo ""
echo "==> 3. Memoria residente en reposo (VmRSS / PSS)"
"$BIN" -e sleep 2 &
PID=$!
sleep 0.8
if [[ -r "/proc/$PID/smaps_rollup" ]]; then
  awk '/^(Rss|Pss):/ { printf "%s %.2f MiB\n", $1, $2/1024 }' "/proc/$PID/smaps_rollup"
elif [[ -r "/proc/$PID/status" ]]; then
  grep -E '^VmRSS:' "/proc/$PID/status" || true
fi
kill "$PID" 2>/dev/null || true
wait "$PID" 2>/dev/null || true

echo ""
echo "==> 4. Throughput de salida masiva (200,000 líneas)"
python3 - "$BIN" <<'PY'
import subprocess, sys, time

t0 = time.perf_counter()
subprocess.run([sys.argv[1], "-e", "sh", "-c", "seq 1 200000"], check=True)
dt_ms = (time.perf_counter() - t0) * 1000.0
print(f"seq 1 200000 (incluye apertura/cierre): {dt_ms:.1f} ms")
PY
