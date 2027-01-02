#!/bin/bash
# Downloads Gemma 4 on Linux as the app does, and writes English with it: once
# as it comes, and once with an engine whose graphics card fails. Speed on this
# machine says nothing about a person's. Run by .github/workflows/try-gemma.yml.
set -euo pipefail
if [ "${GITHUB_ACTIONS:-}" != true ]; then
  echo "This only runs on a GitHub Actions machine." >&2
  exit 1
fi
data=$(mktemp -d)
export ENBATE7_APPLICATION_SUPPORT_DIR="$data" ENBATE7_NO_AUDIO=1
live() { cargo test --locked --bin enbate7 -- --ignored --nocapture --exact "dictation::local_model::$1"; }
# The build image has no pgrep.
engines() { grep -lz "^--ctx-size$" /proc/[0-9]*/cmdline 2> /dev/null | grep .; }
alone() {
  if engines; then
    echo "FAILED: the engine is still running" >&2
    exit 1
  fi
}

echo "== the tests that need no download"
cargo test --locked --bin enbate7 -- dictation::local_model
echo "== download it"
live tests::live_download_gets_ready
server=$(find "$data" -name llama-server -type f)
"$server" --list-devices
echo "== write English"
live tests::live_gemma_writes_english | tee english.txt
grep -q "3/3 right" english.txt
echo "== give the memory back"
live engine::tests::live_idle_engine_is_unloaded
alone

echo "== a graphics card that fails"
broken="$data/broken-llama-server"
cat > "$broken" <<SCRIPT
#!/bin/bash
case " \$* " in *" --device none "*) exec "$server" "\$@" ;; esac
echo tried >> "$data/tried"
kill -ABRT \$\$
SCRIPT
chmod +x "$broken"
ENBATE7_LLAMA_SERVER="$broken" live tests::live_gemma_writes_english | tee english.txt
grep -q "3/3 right" english.txt
[ "$(wc -l < "$data/tried")" = 1 ] || { echo "FAILED: the card was not tried once" >&2; exit 1; }
find "$data" -name no-gpu | grep -q . || { echo "FAILED: it was not remembered" >&2; exit 1; }
echo "== remembered the next time"
ENBATE7_LLAMA_SERVER="$broken" live tests::live_gemma_writes_english
[ "$(wc -l < "$data/tried")" = 1 ] || { echo "FAILED: the card was tried again" >&2; exit 1; }

echo "== Enbate7 is killed while it runs"
live engine::tests::live_engine_waits_to_be_killed > waiting.txt 2>&1 &
for _ in $(seq 120); do
  grep -qs "^ready " waiting.txt && break
  sleep 1
done
pid=$(sed -n 's/^ready //p' waiting.txt)
[ -n "$pid" ] || { cat waiting.txt; echo "FAILED: it never got ready" >&2; exit 1; }
engines > /dev/null || { echo "FAILED: no engine was running" >&2; exit 1; }
kill -9 "$pid"
sleep 2
alone
echo "== done"
