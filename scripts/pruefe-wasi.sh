#!/usr/bin/env bash
# Prüft, dass das Plugin keine WASI-2-Schnittstellen importiert.
# Pumpkin 0.3.0 linkt nur WASI 0.3 – ein Import wie wasi:io/poll@0.2.x lässt das Laden scheitern.
# Hinweis: pumpkin:plugin/...@0.2.0 ist Pumpkins eigene API-Version und ist erlaubt.
set -euo pipefail
datei="${1:?Pfad zur .wasm-Datei angeben}"

if ! head -c 8 "$datei" | od -A n -t x1 | grep -q "00 61 73 6d 0d 00 01 00"; then
  echo "FEHLER: $datei ist keine WASM-Komponente." >&2
  exit 1
fi

treffer=$(grep -aoE 'wasi:[a-z-]+/[a-z-]+@0\.2\.[0-9]+' "$datei" | sort -u || true)
if [ -n "$treffer" ]; then
  echo "FEHLER: WASI-2-Importe gefunden – Pumpkin 0.3.0 kann das Plugin nicht laden:" >&2
  echo "$treffer" >&2
  exit 1
fi
echo "OK: keine WASI-2-Importe. Gefundene WASI-Schnittstellen:"
grep -aoE 'wasi:[a-z-]+/[a-z-]+@[0-9]+\.[0-9]+\.[0-9]+' "$datei" | sort -u
