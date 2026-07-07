#!/usr/bin/env bash
#
# Linux Ricer — one-command launcher.
#
#   ./run.sh            Launch the desktop GUI (chat + live VNC preview)
#   ./run.sh test       Quick AI connectivity check (no VM, no tools)
#   ./run.sh chat "..." Run the agent loop headless in the terminal
#   ./run.sh build      Produce a distributable bundle (AppImage/.deb)
#   ./run.sh doctor     Check prerequisites and print what's missing
#
# The script is idempotent: it bootstraps config, builds the yeast
# engine, installs frontend deps, and resolves your API key before
# handing off to whatever mode you asked for.

set -euo pipefail

# ── Paths ──────────────────────────────────────────────────────────
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
YEAST_DIR="$(cd "$ROOT/../yeast" 2>/dev/null && pwd || true)"
APP_DIR="$ROOT/app"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/linux-ricer"
CONFIG_FILE="$CONFIG_DIR/settings.toml"
ENV_FILE="$ROOT/.env"

# ── Pretty output ──────────────────────────────────────────────────
if [[ -t 1 ]]; then
  BOLD=$'\e[1m'; DIM=$'\e[2m'; RESET=$'\e[0m'
  GREEN=$'\e[32m'; RED=$'\e[31m'; YELLOW=$'\e[33m'; CYAN=$'\e[36m'; MAGENTA=$'\e[35m'
else
  BOLD=""; DIM=""; RESET=""; GREEN=""; RED=""; YELLOW=""; CYAN=""; MAGENTA=""
fi

ok()   { printf "  ${GREEN}✓${RESET} %s\n" "$1"; }
warn() { printf "  ${YELLOW}!${RESET} %s\n" "$1"; }
bad()  { printf "  ${RED}✗${RESET} %s\n" "$1"; }
step() { printf "\n${BOLD}${CYAN}▸ %s${RESET}\n" "$1"; }
die()  { printf "\n${RED}${BOLD}error:${RESET} %s\n" "$1" >&2; exit 1; }

banner() {
  printf "${GREEN}${BOLD}"
  cat <<'ART'
   __    _                    ____  _
  / /   (_)___  __  ___  __  / __ \(_)_______  _____
 / /   / / __ \/ / / / |/_/ / /_/ / / ___/ _ \/ ___/
/ /___/ / / / / /_/ />  <  / _, _/ / /__/  __/ /
\____/_/_/ /_/\__,_/_/|_| /_/ |_/_/\___/\___/_/
ART
  printf "${RESET}${DIM}  describe a desktop → get a real, bootable Linux rice${RESET}\n"
}

# ── Prerequisite checks ────────────────────────────────────────────
have() { command -v "$1" >/dev/null 2>&1; }

doctor() {
  step "Checking prerequisites"
  local missing=0
  if have cargo; then ok "cargo $(cargo --version | awk '{print $2}')"; else bad "cargo (install Rust: https://rustup.rs)"; missing=1; fi
  if have node;  then ok "node $(node --version)"; else bad "node (install Node 18+)"; missing=1; fi
  if have npm;   then ok "npm $(npm --version)"; else bad "npm"; missing=1; fi
  if have go;    then ok "go $(go version | awk '{print $3}')"; else warn "go — only needed to rebuild the yeast engine"; fi

  if [[ -x "$YEAST_DIR/yeast" ]]; then ok "yeast engine built"; else warn "yeast engine not built yet (will build)"; fi

  if [[ -e /dev/kvm && -r /dev/kvm && -w /dev/kvm ]]; then
    ok "KVM available (live VM preview will work)"
  elif [[ -e /dev/kvm ]]; then
    warn "/dev/kvm exists but not accessible — add yourself to the 'kvm' group"
  else
    warn "no /dev/kvm — the live preview step needs QEMU/KVM"
  fi

  # WebKitGTK is required by Tauri on Linux.
  if pkg-config --exists webkit2gtk-4.1 2>/dev/null || pkg-config --exists webkit2gtk-4.0 2>/dev/null; then
    ok "webkit2gtk (Tauri webview)"
  else
    warn "webkit2gtk not found — on Fedora: sudo dnf install webkit2gtk4.1-devel"
  fi

  [[ $missing -eq 0 ]] || die "install the missing tools above, then re-run."
}

# ── Bootstrap steps ────────────────────────────────────────────────
ensure_yeast() {
  [[ -n "$YEAST_DIR" ]] || die "cannot find the yeast/ repo next to linux-ricer/"
  if [[ ! -x "$YEAST_DIR/yeast" ]]; then
    step "Building the yeast engine (one-time)"
    have go || die "go is required to build yeast (https://go.dev/dl)"
    ( cd "$YEAST_DIR" && go build -o yeast ./cmd/yeast )
    ok "built $YEAST_DIR/yeast"
  fi
  export YEAST_BIN="$YEAST_DIR/yeast"
}

ensure_deps() {
  if [[ ! -d "$APP_DIR/node_modules" ]]; then
    step "Installing frontend dependencies (one-time)"
    ( cd "$APP_DIR" && npm install )
    ok "npm packages installed"
  fi
}

ensure_config() {
  if [[ ! -f "$CONFIG_FILE" ]]; then
    step "Writing default config"
    mkdir -p "$CONFIG_DIR"
    cat > "$CONFIG_FILE" <<'EOF'
[ai]
provider = "zen"
model = "deepseek-v4-flash-free"
base_url = ""

[ui]
theme = "dark"
accent = "#22c55e"
EOF
    ok "created $CONFIG_FILE (provider: zen, free model)"
  fi
}

# Resolve the API key: env var wins, then .env file, then prompt (and
# offer to save). Skipped for keyless providers like Ollama.
ensure_key() {
  local provider
  provider="$(awk -F'"' '/^provider/{print $2; exit}' "$CONFIG_FILE" 2>/dev/null || echo zen)"
  if [[ "$provider" == "ollama" ]]; then
    ok "provider '$provider' needs no API key"
    return
  fi

  if [[ -n "${LINUX_RICER_API_KEY:-}" ]]; then
    ok "API key from environment"
    return
  fi
  if [[ -f "$ENV_FILE" ]]; then
    # shellcheck disable=SC1090
    set -a; source "$ENV_FILE"; set +a
    if [[ -n "${LINUX_RICER_API_KEY:-}" ]]; then
      ok "API key from .env"
      return
    fi
  fi

  step "API key needed for provider '$provider'"
  printf "  Paste your key (input hidden), or leave blank to set it later in the app:\n  ${DIM}> ${RESET}"
  read -rs key; echo
  if [[ -n "$key" ]]; then
    export LINUX_RICER_API_KEY="$key"
    printf "  Save it to ${BOLD}%s${RESET} for next time? [y/N] " "$ENV_FILE"
    read -r save
    if [[ "$save" =~ ^[Yy]$ ]]; then
      printf 'LINUX_RICER_API_KEY=%s\n' "$key" > "$ENV_FILE"
      chmod 600 "$ENV_FILE"
      ok "saved (and .env is gitignored)"
    fi
  else
    warn "no key set — the GUI will show 'no API key'; add it via the ⚙ Settings dialog"
  fi
}

# ── Modes ──────────────────────────────────────────────────────────
mode_gui() {
  banner; doctor; ensure_yeast; ensure_deps; ensure_config; ensure_key
  step "Launching the desktop app"
  printf "  ${DIM}first launch compiles the Rust backend — this can take a minute${RESET}\n\n"
  cd "$APP_DIR"
  exec npm run tauri dev
}

mode_test() {
  banner; ensure_config; ensure_key
  step "Testing AI connectivity (${MAGENTA}no VM, no tools${RESET})"
  cd "$ROOT"
  cargo run --quiet --bin linux-ricer -- ask "Reply with exactly: PONG" --events
}

mode_chat() {
  shift || true
  local prompt="${*:-Make a dark green i3 desktop called TwargaOS with kitty and rofi}"
  banner; ensure_yeast; ensure_config; ensure_key
  step "Running the agent loop headless"
  printf "  ${DIM}prompt:${RESET} %s\n" "$prompt"
  cd "$ROOT"
  exec cargo run --quiet --bin linux-ricer -- chat "$prompt" --events
}

mode_build() {
  banner; doctor; ensure_yeast; ensure_deps
  step "Building a distributable bundle"
  cd "$APP_DIR"
  exec npm run tauri build
}

# ── Dispatch ───────────────────────────────────────────────────────
case "${1:-gui}" in
  gui|"")   mode_gui ;;
  test)     mode_test ;;
  chat)     mode_chat "$@" ;;
  build)    mode_build ;;
  doctor)   banner; doctor ;;
  -h|--help|help)
    banner
    cat <<EOF

${BOLD}Usage:${RESET} ./run.sh [command]

  ${GREEN}(none)${RESET}       Launch the desktop GUI
  ${GREEN}test${RESET}         Quick AI connectivity check
  ${GREEN}chat "…"${RESET}     Run the agent loop in the terminal
  ${GREEN}build${RESET}        Build an installable bundle
  ${GREEN}doctor${RESET}       Check prerequisites only
EOF
    ;;
  *) die "unknown command '$1' — try ./run.sh help" ;;
esac
