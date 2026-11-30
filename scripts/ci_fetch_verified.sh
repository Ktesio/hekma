#!/usr/bin/env bash
# Fetch a pinned release tarball into a cache path, verified by sha256.
#
#   scripts/ci_fetch_verified.sh URL SHA256 DEST
#
# CI keeps DEST in actions/cache (keyed on the tool version and OS), so a
# warm run downloads nothing. The sha256 is checked on EVERY run, cached
# copy included; a cached copy that does not match is discarded and
# fetched again. A download is retried with backoff, because GitHub's
# release downloads throttle under load (HTTP 618 on 2026-11-30, four
# failed test jobs in one day). Each failed attempt is printed as a
# workflow warning, never retried silently.
set -euo pipefail

url="$1"
want="$2"
dest="$3"
attempts="${CI_FETCH_ATTEMPTS:-5}"
base_delay="${CI_FETCH_BASE_DELAY:-5}"

sha_of() {
  local got
  got="$(sha256sum "$1" 2>/dev/null || shasum -a 256 "$1")"
  got="${got%% *}"
  printf '%s' "${got#\\}"
}

if [ -s "$dest" ]; then
  got="$(sha_of "$dest")"
  if [ "$got" = "$want" ]; then
    echo "cached $(basename "$dest") verified (sha256 $want)"
    exit 0
  fi
  echo "::warning::cached $(basename "$dest") has sha256 $got, want $want; fetching it again"
  rm -f "$dest"
fi

mkdir -p "$(dirname "$dest")"
tmp="$dest.part"
attempt=1
while true; do
  if curl --proto '=https' --tlsv1.2 -fsSL "$url" -o "$tmp"; then
    break
  fi
  if [ "$attempt" -ge "$attempts" ]; then
    echo "::error::download failed after $attempts attempts: $url" >&2
    rm -f "$tmp"
    exit 1
  fi
  delay=$((base_delay * (1 << (attempt - 1))))
  echo "::warning::download attempt $attempt/$attempts failed ($url); retrying in ${delay}s"
  sleep "$delay"
  attempt=$((attempt + 1))
done

got="$(sha_of "$tmp")"
if [ "$got" != "$want" ]; then
  echo "::error::sha256 mismatch for $url: want $want, got $got" >&2
  rm -f "$tmp"
  exit 2
fi
mv "$tmp" "$dest"
echo "fetched $(basename "$dest") (sha256 $want)"
