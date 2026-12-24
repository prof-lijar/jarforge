#!/usr/bin/env bash
# Install only pinned artifacts into a Jarforge-owned prefix; no sudo, npm
# lifecycle scripts, provider login, PATH mutation or apt source modification.
set -euo pipefail
umask 077
mode=plan
root="${XDG_DATA_HOME:-${HOME:?HOME required}/.local/share}/jarforge/toolchain"
usage() { printf '%s\n' 'Jarforge managed toolchain' 'Usage: scripts/provision-tools.sh [--plan | --apply] [--root ABSOLUTE_DIR]' 'Installs verified gh, Supabase, native Vercel, Node/npm and jq in an isolated prefix. No system packages or logins.'; }
while (($#)); do
  case "$1" in
    --plan) mode=plan ;;
    --apply) mode=apply ;;
    --root) shift; (($#)) || { usage >&2; exit 64; }; root="$1" ;;
    --help|-h) usage; exit 0 ;;
    *) usage >&2; exit 64 ;;
  esac; shift
done
[[ "$root" == /* && "$root" != / ]] || { echo 'Use an absolute, dedicated toolchain root.' >&2; exit 64; }
case "$(uname -s):$(uname -m)" in
  Linux:x86_64) arch=x86_64 ;;
  Linux:aarch64|Linux:arm64) arch=aarch64 ;;
  *) echo 'Unsupported Linux architecture.' >&2; exit 1 ;;
esac
if ! getconf GNU_LIBC_VERSION >/dev/null 2>&1; then echo 'This initial lock supports glibc Linux, not musl.' >&2; exit 1; fi
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
lock="$repo/manifests/releases.tsv"
printf 'Managed toolchain: %s (%s, %s mode)\n' "$root" "$arch" "$mode"
awk -F '\t' -v arch="$arch" '$2 == arch {printf "  %-12s v%s (%s)\n",$1,$3,$4}' "$lock"
printf 'System prerequisite commands (not installed automatically): git python3 curl ca-certificates tar unzip xz sha256sum sha512sum\n'
if [[ "$mode" == plan ]]; then exit 0; fi
[[ "$(id -u)" != 0 ]] || { echo 'Run as a normal user.' >&2; exit 1; }
for cmd in curl tar xz sha256sum sha512sum awk install mktemp flock; do
  command -v "$cmd" >/dev/null || { echo "Required prerequisite missing: $cmd" >&2; exit 1; }
done
[[ ! -L "$root" ]] || { echo 'Refusing symlink toolchain root.' >&2; exit 1; }
if [[ -e "$root" && ! -d "$root" ]]; then echo 'Toolchain root is not a directory.' >&2; exit 1; fi
if [[ -d "$root" && ! -f "$root/.jarforge-toolchain" && -n "$(ls -A -- "$root")" ]]; then
  echo 'Nonempty directory is not a recognized Jarforge toolchain; choose a dedicated root.' >&2; exit 1
fi
[[ ! -L "$root/.jarforge-toolchain" ]] || { echo 'Unsafe ownership marker.' >&2; exit 1; }
if [[ -e "$root/.jarforge-toolchain" ]]; then
  [[ -f "$root/.jarforge-toolchain" && "$(cat "$root/.jarforge-toolchain")" == jarforge-toolchain-v1 ]] || { echo 'Unknown toolchain marker.' >&2; exit 1; }
fi
mkdir -p -- "$root/releases"
printf '%s\n' 'jarforge-toolchain-v1' > "$root/.jarforge-toolchain"
[[ ! -L "$root/releases" && -d "$root/releases" ]] || { echo 'Unsafe releases directory.' >&2; exit 1; }
# Serialize writes to our own prefix, leaving existing installs unchanged on failure.
[[ ! -L "$root/.install-lock" ]] || { echo 'Unsafe lock path.' >&2; exit 1; }
exec 9>"$root/.install-lock"
flock -n 9 || { echo 'Another Jarforge tool install is running.' >&2; exit 1; }
stage=''
pointer=''
trap '[[ -z "${stage:-}" ]] || rm -rf -- "$stage"; [[ -z "${pointer:-}" ]] || rm -f -- "$pointer"' EXIT
fingerprint=$(sha256sum "$lock" | awk '{print $1}')
release="$arch-$fingerprint"
target="$root/releases/$release"
current="$root/current"
if [[ -e "$current" && ! -L "$current" ]]; then echo 'Current path is not a Jarforge symlink; refusing to replace.' >&2; exit 1; fi
if [[ -L "$current" ]]; then
  existing=$(readlink "$current")
  [[ "$existing" =~ ^releases/(aarch64|x86_64)-[a-f0-9]{64}$ ]] || { echo 'Unrecognized current pointer; refusing to replace.' >&2; exit 1; }
fi
if [[ -e "$target" || -L "$target" ]]; then
  [[ -d "$target" && ! -L "$target" && -f "$target/.complete" ]] || { echo 'Incomplete or unsafe release directory; inspect manually.' >&2; exit 1; }
  [[ "$(cat "$target/.complete")" == "$fingerprint" ]] || { echo 'Release fingerprint mismatch.' >&2; exit 1; }
  (cd "$target"; sha256sum --status -c .binary-checksums) || { echo 'Managed binaries changed; refusing reuse.' >&2; exit 1; }
  echo 'Verified existing managed release.'
else
  stage=$(mktemp -d -- "$root/releases/.stage.XXXXXX")
  mkdir -- "$stage/bin" "$stage/downloads"
  count=0
  while IFS=$'\t' read -r tool rowarch ver algorithm digest url member; do
    [[ "$rowarch" == "$arch" ]] || continue
    [[ "$tool" =~ ^(gh|supabase|vercel|node|jq)$ && "$ver" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Invalid release entry.' >&2; exit 1; }
    case "$tool:$url" in
      gh:https://github.com/cli/cli/releases/download/*|supabase:https://github.com/supabase/cli/releases/download/*|vercel:https://registry.npmjs.org/@vercel/vc-native-linux-*|node:https://nodejs.org/dist/*|jq:https://github.com/jqlang/jq/releases/download/*) ;;
      *) echo 'Unexpected release origin.' >&2; exit 1 ;;
    esac
    case "$algorithm" in
      sha256) [[ "$digest" =~ ^[a-f0-9]{64}$ ]] || exit 1 ;;
      sha512) [[ "$digest" =~ ^[a-f0-9]{128}$ ]] || exit 1 ;;
      *) exit 1 ;;
    esac
    archive="$stage/downloads/$tool"
    printf 'Fetching %s %s\n' "$tool" "$ver"
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --connect-timeout 15 --max-time 300 --retry 2 --output "$archive" "$url"
    actual=$("${algorithm}sum" "$archive" | awk '{print $1}')
    [[ "$actual" == "$digest" ]] || { echo "Integrity check failed for $tool; nothing activated." >&2; exit 1; }
    if [[ "$tool" == node ]]; then
      mkdir -- "$stage/node"
      # Official, hash-pinned Node distribution. Extract only the expected prefix.
      tar -xJf "$archive" --no-same-owner --no-same-permissions --strip-components=1 -C "$stage/node" "$member"
      for exe in node npm npx; do
        [[ -e "$stage/node/bin/$exe" ]] || { echo "Node package lacks $exe" >&2; exit 1; }
        ln -s "../node/bin/$exe" "$stage/bin/$exe"
      done
    elif [[ "$tool" == jq ]]; then
      [[ "$member" == "-" ]] || { echo "Unexpected jq manifest entry." >&2; exit 1; }
      install -m 0755 -- "$archive" "$stage/bin/jq"
    else
      tar -xOzf "$archive" "$member" > "$stage/bin/$tool"
      chmod 0755 "$stage/bin/$tool"
    fi
    count=$((count+1))
  done < "$lock"
  [[ "$count" == 5 ]] || { echo 'Expected exactly five locked releases.' >&2; exit 1; }
  # No provider credentials in these version-only commands, no network login.
  for exe in gh supabase vercel node npm jq; do
    printf 'Checking %s: ' "$exe"
    version_output=$(env -i PATH="$stage/bin:/usr/bin:/bin" HOME="$stage/downloads" NO_COLOR=1 CI=1 timeout 15 "$stage/bin/$exe" --version 2>&1)
    if [[ "$exe" != npm ]]; then
      expected=$(awk -F '\t' -v arch="$arch" -v tool="$exe" '$1 == tool && $2 == arch {print $3}' "$lock")
      [[ "$version_output" == *"$expected"* ]] || { echo "$exe version mismatch." >&2; exit 1; }
    fi
    printf '%s\n' "$version_output"
  done
  # Record actual managed executables (and npm/npx symlink target content).
  (cd "$stage"; sha256sum bin/gh bin/supabase bin/vercel bin/node bin/npm bin/npx bin/jq > .binary-checksums)
  rm -rf -- "$stage/downloads"
  printf '%s\n' "$fingerprint" > "$stage/.complete"
  mv -T -- "$stage" "$target"
  stage=''
fi
pointer=$(mktemp -- "$root/.current.XXXXXX")
rm -f -- "$pointer"
ln -s "releases/$release" "$pointer"
mv -Tf -- "$pointer" "$current"
printf 'Managed tools ready: %s/bin\nTo use only in your current shell:\n  export PATH="%s/bin:$PATH"\n' "$current" "$current"
