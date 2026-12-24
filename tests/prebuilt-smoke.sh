#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
[[ $# == 1 ]] || exit 64
binary=$(realpath -- "$1")
digest=$(sha256sum -- "$binary"); digest=${digest%% *}
destination=$(mktemp -d)
trap 'rm -rf -- "$destination"' EXIT
"$root/install.sh" --plan --binary "$binary" --sha256 "$digest" --bin-dir "$destination"
test ! -e "$destination/jarforge"
"$root/install.sh" --install --binary "$binary" --sha256 "$digest" --bin-dir "$destination"
"$destination/jarforge" --version
"$root/install.sh" --install --binary "$binary" --sha256 "$digest" --bin-dir "$destination"
bad=$(printf '0%.0s' {1..64})
if "$root/install.sh" --install --binary "$binary" --sha256 "$bad" --bin-dir "$destination" --replace; then
  echo 'Corrupt digest was accepted' >&2; exit 1
fi
cmp -s "$binary" "$destination/jarforge"
echo 'Prebuilt install, repeat and corrupt digest rejection passed.'
