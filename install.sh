#!/usr/bin/env bash
# Development source bootstrap and optional pinned tool provisioning.
# CI-built binaries can be installed with an independently obtained SHA256. No sudo or shell edits.
set -euo pipefail

mode=plan
replace=false
tools=false
binary=""
expected=""
bin_dir="${HOME:?HOME must be set}/.local/bin"
usage() { printf '%s\n' 'Jarforge source bootstrap' 'Usage: ./install.sh [--plan | --install] [--bin-dir ABSOLUTE_PATH] [--replace] [--tools] [--binary FILE --sha256 HEX]' 'Default is read-only --plan. --install builds Jarforge unless a verified prebuilt binary is supplied; --tools also provisions the checksum-pinned managed provider tools.'; }
while (($#)); do
  case "$1" in
    --plan) mode=plan ;;
    --install) mode=install ;;
    --replace) replace=true ;;
    --tools) tools=true ;;
    --binary) shift; (($#)) || { usage >&2; exit 64; }; binary="$1" ;;
    --sha256) shift; (($#)) || { usage >&2; exit 64; }; expected="$1" ;;
    --bin-dir) shift; (($#)) || { usage >&2; exit 64; }; bin_dir="$1" ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 64 ;;
  esac
  shift
done
if [[ -n "$binary" || -n "$expected" ]]; then
  [[ -n "$binary" && "$expected" =~ ^[0-9a-fA-F]{64}$ ]] || { echo "Provide both --binary and a 64-digit --sha256 from a trusted source." >&2; exit 64; }
  expected=${expected,,}
fi
[[ "$bin_dir" == /* ]] || { echo 'Installation directory must be absolute.' >&2; exit 64; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
case "$(uname -s):$(uname -m)" in
  Linux:aarch64|Linux:arm64|Linux:x86_64) ;;
  *) echo 'Unsupported platform: Linux ARM64 and x86_64 only.' >&2; exit 1 ;;
esac
printf 'Platform: %s %s\nMode: %s\nInstall destination: %s/jarforge\n' "$(uname -s)" "$(uname -m)" "$mode" "$bin_dir"
if [[ -n "$binary" ]]; then
  printf 'Prebuilt binary mode: SHA256 must match the independently trusted digest. No Rust needed.\n'
else
  printf 'Source build requires Cargo and Rust 1.85+.\n'
fi
printf 'No credentials or system packages will be changed.\n'
if [[ "$mode" == plan ]]; then
  cat "$root/manifests/tools.tsv"
  if [[ "$tools" == true ]]; then "$root/scripts/provision-tools.sh" --plan; fi
  exit 0
fi
if [[ "$(id -u)" == 0 ]]; then echo 'Run as your normal user, not root.' >&2; exit 1; fi
if [[ -n "$binary" ]]; then
  [[ -f "$binary" && ! -L "$binary" ]] || { echo 'Prebuilt binary must be a regular file, not a symlink.' >&2; exit 1; }
  command -v sha256sum >/dev/null || { echo 'sha256sum is required.' >&2; exit 1; }
  source_binary="$binary"
else
  command -v cargo >/dev/null || { echo 'Cargo is required for this source bootstrap. Install Rust from rust-lang.org/tools/install.' >&2; exit 1; }
  cd "$root"
  cargo build --release --locked --target-dir "$root/target"
  source_binary="$root/target/release/jarforge"
fi
# Do not replace a different executable or follow a symlink by default.
mkdir -p -- "$bin_dir"
target="$bin_dir/jarforge"
[[ ! -L "$target" ]] || { echo 'Refusing symlink destination.' >&2; exit 1; }
# Copy and verify the staged bytes before any execution or replacement.
staged=$(mktemp -- "$bin_dir/.jarforge.XXXXXX")
trap 'rm -f -- "$staged"' EXIT
install -m 0755 -- "$source_binary" "$staged"
if [[ -n "$binary" ]]; then
  actual=$(sha256sum -- "$staged"); actual=${actual%% *}
  [[ "$actual" == "$expected" ]] || { echo 'Prebuilt SHA256 mismatch; existing installation preserved.' >&2; exit 1; }
fi
if [[ -e "$target" ]]; then
  [[ -f "$target" ]] || { echo 'Destination is not a regular file.' >&2; exit 1; }
  if cmp -s -- "$staged" "$target"; then
    printf 'Jarforge already installed: %s\n' "$target"; "$staged" --version; if [[ "$tools" == true ]]; then "$root/scripts/provision-tools.sh" --apply; fi; exit 0
  fi
  if [[ "$replace" != true ]]; then echo 'Existing different Jarforge binary; use --replace after review.' >&2; exit 1; fi
fi
"$staged" --version
mv -T -- "$staged" "$target"
printf 'Installed: %s\nRun: %s doctor\n' "$target" "$target"

if [[ "$tools" == true ]]; then "$root/scripts/provision-tools.sh" --apply; fi
