#!/usr/bin/env bash
# Only file fixtures, never the user's library, clipboard, microphone or router.
set -eu
fixture=$(mktemp -d "${TMPDIR:-/tmp}/enbate7-annotation-check.XXXXXX")
trap 'rm -rf "$fixture"' EXIT
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export HOME="$fixture" USERPROFILE="$fixture" ENBATE7_APPLICATION_SUPPORT_DIR="$fixture/enbate7"
export APPDATA="$fixture/roaming" LOCALAPPDATA="$fixture/local" XDG_CONFIG_HOME="$fixture/config"
export XDG_DATA_HOME="$fixture/data" XDG_STATE_HOME="$fixture/state" XDG_CACHE_HOME="$fixture/cache"
export ENBATE7_DISABLE_UPDATES=1 SCRAWL_CONFIG="$fixture/no-config.json"
export SCRAWL_HELPER="$fixture/no-helper" SCRAWL_UI_HELPER="$fixture/no-ui-helper"
filters=(enbate7_annotation history::annotations::tests capture_host::library::tests paste::recent::tests rune_ui::history::unified::proof::one_history)
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    scripts/check "${filters[@]}"
else
    # A synced worker has sources but no Git metadata. Run the same scoped
    # nextest stage; run the Git-based code shape and pin checks in the checkout.
    cargo nextest run --locked -p enbate7 -p scrawl-router -p scrawl-capture "${filters[@]}"
fi
