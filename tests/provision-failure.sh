#!/usr/bin/env bash
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/fake-bin"
cat > "$tmp/fake-bin/curl" <<'CURL'
#!/usr/bin/env bash
set -e
while (($#)); do
  if [[ "$1" == --output ]]; then printf 'invalid archive' > "$2"; exit 0; fi
  shift
done
exit 1
CURL
chmod +x "$tmp/fake-bin/curl"
"$repo/scripts/provision-tools.sh" --plan --root "$tmp/plan" >/dev/null
[[ ! -e "$tmp/plan" ]]
if PATH="$tmp/fake-bin:$PATH" "$repo/scripts/provision-tools.sh" --apply --root "$tmp/failed" > "$tmp/result" 2>&1; then
  echo 'FAILED: corrupted archive accepted' >&2; exit 1
fi
grep -q 'Integrity check failed' "$tmp/result"
[[ ! -e "$tmp/failed/current" && -z "$(ls -A "$tmp/failed/releases")" ]]
mkdir -p "$tmp/unrelated"
printf 'keep' > "$tmp/unrelated/sentinel"
if "$repo/scripts/provision-tools.sh" --apply --root "$tmp/unrelated" > "$tmp/unrelated-result" 2>&1; then
  echo 'FAILED: unrelated root accepted' >&2; exit 1
fi
grep -q 'Nonempty directory' "$tmp/unrelated-result"
[[ "$(cat "$tmp/unrelated/sentinel")" == keep ]]
echo 'PASS: plan is nonmutating, bad checksum rejected and cleaned, unrelated root preserved.'
