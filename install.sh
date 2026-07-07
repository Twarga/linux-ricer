#!/usr/bin/env bash
#
# Linux Ricer — installer
#
# Detects your distro, installs system dependencies, builds the yeast
# engine, installs frontend packages, and verifies everything works.
#
#   curl -fsSL https://raw.githubusercontent.com/Twarga/linux-ricer/master/install.sh | bash
#   # or
#   ./install.sh
#

set -euo pipefail

# ── Colors ──────────────────────────────────────────────────────
if [[ -t 1 ]]; then
  BOLD=$'\e[1m'; DIM=$'\e[2m'; RESET=$'\e[0m'
  GREEN=$'\e[32m'; RED=$'\e[31m'; YELLOW=$'\e[33m'; CYAN=$'\e[36m'
else
  BOLD="" DIM="" RESET="" GREEN="" RED="" YELLOW="" CYAN=""
fi

ok()   { printf "  ${GREEN}✓${RESET} %s\n" "$1"; }
warn() { printf "  ${YELLOW}!${RESET} %s\n" "$1"; }
bad()  { printf "  ${RED}✗${RESET} %s\n" "$1"; }
step() { printf "\n${BOLD}${CYAN}▸ %s${RESET}\n" "$1"; }
die()  { printf "\n${RED}${BOLD}error:${RESET} %s\n" "$1" >&2; exit 1; }

banner() {
  printf "\n${GREEN}${BOLD}"
  cat <<'ART'
   __    _                    ____  _
  / /   (_)___  __  ___  __  / __ \(_)_______  _____
 / /   / / __ \/ / / / |/_/ / /_/ / / ___/ _ \/ ___/
/ /___/ / / / / /_/ />  <  / _, _/ / /__/  __/ /
\____/_/_/ /_/\__,_/_/|_| /_/ |_/_/\___/\___/_/
ART
  printf "${RESET}\n"
  printf "  ${DIM}Installer — sets up everything you need to run Linux Ricer${RESET}\n\n"
}

# ── Detect distro ───────────────────────────────────────────────
detect_distro() {
  if [[ -f /etc/os-release ]]; then
    . /etc/os-release
    echo "${ID:-unknown}"
  else
    echo "unknown"
  fi
}

# ── Install system dependencies ─────────────────────────────────
install_deps() {
  local distro
  distro="$(detect_distro)"
  step "Installing system dependencies (${distro})"

  case "$distro" in
    fedora|rhel|centos)
      sudo dnf install -y \
        gcc gcc-c++ make \
        webkit2gtk4.1-devel \
        openssl-devel \
        curl wget \
        librsvg2-devel \
        file \
        qemu-kvm qemu-img \
        libvirt \
        golang \
        nodejs npm \
        2>&1 | tail -3
      ok "Fedora packages installed"
      ;;
    ubuntu|debian|pop|linuxmint)
      sudo apt-get update -qq
      sudo apt-get install -y \
        build-essential \
        libwebkit2gtk-4.1-dev \
        libssl-dev \
        curl wget \
        librsvg2-dev \
        file \
        qemu-kvm qemu-utils \
        libvirt-daemon-system \
        golang-go \
        nodejs npm \
        2>&1 | tail -3
      ok "Debian/Ubuntu packages installed"
      ;;
    arch|manjaro|endeavouros)
      sudo pacman -S --noconfirm --needed \
        base-devel \
        webkit2gtk-4.1 \
        openssl \
        curl wget \
        librsvg \
        file \
        qemu-full \
        libvirt \
        go \
        nodejs npm \
        2>&1 | tail -3
      ok "Arch packages installed"
      ;;
    opensuse*|suse*)
      sudo zypper install -y \
        gcc gcc-c++ make \
        webkit2gtk3-devel \
        libopenssl-devel \
        curl wget \
        librsvg-devel \
        file \
        qemu-kvm \
        libvirt \
        go \
        nodejs npm \
        2>&1 | tail -3
      ok "openSUSE packages installed"
      ;;
    *)
      warn "Unknown distro '${distro}' — install these manually:"
      warn "  - gcc, make, webkit2gtk-4.1-dev, openssl-dev"
      warn "  - qemu-kvm, go, nodejs, npm"
      ;;
  esac
}

# ── Install Rust if missing ─────────────────────────────────────
ensure_rust() {
  if command -v cargo >/dev/null 2>&1; then
    ok "Rust $(rustc --version | awk '{print $2}') already installed"
    return
  fi
  step "Installing Rust via rustup"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
  ok "Rust installed"
}

# ── Build yeast engine ──────────────────────────────────────────
build_yeast() {
  local root="$1"
  local yeast_dir
  yeast_dir="$(cd "$root/.." && pwd)/yeast"

  if [[ ! -d "$yeast_dir" ]]; then
    step "Cloning the yeast VM engine"
    git clone https://github.com/Twarga/yeast.git "$yeast_dir"
  fi

  if [[ -x "$yeast_dir/yeast" ]]; then
    ok "yeast engine already built"
    return
  fi

  step "Building the yeast engine"
  (cd "$yeast_dir" && go build -o yeast ./cmd/yeast)
  ok "built $yeast_dir/yeast"
}

# ── Install frontend deps ──────────────────────────────────────
install_frontend() {
  local app_dir="$1/app"
  if [[ -d "$app_dir/node_modules" ]]; then
    ok "Frontend dependencies already installed"
    return
  fi
  step "Installing frontend dependencies"
  (cd "$app_dir" && npm install)
  ok "npm packages installed"
}

# ── Write default config ───────────────────────────────────────
write_config() {
  local config_dir="${XDG_CONFIG_HOME:-$HOME/.config}/linux-ricer"
  local config_file="$config_dir/settings.toml"
  if [[ -f "$config_file" ]]; then
    ok "Config already exists at $config_file"
    return
  fi
  step "Writing default config"
  mkdir -p "$config_dir"
  cat > "$config_file" <<'EOF'
[ai]
provider = "zen"
model = "deepseek-v4-flash-free"
base_url = ""

[ui]
theme = "dark"
accent = "#22c55e"
EOF
  ok "created $config_file (provider: zen, free model)"
}

# ── KVM group check ─────────────────────────────────────────────
check_kvm() {
  if [[ -e /dev/kvm && -r /dev/kvm && -w /dev/kvm ]]; then
    ok "KVM accessible"
  elif [[ -e /dev/kvm ]]; then
    warn "/dev/kvm exists but not accessible"
    warn "Run: sudo usermod -aG kvm $USER && newgrp kvm"
  else
    warn "No /dev/kvm — install qemu-kvm for live VM preview"
  fi
}

# ── Verify ──────────────────────────────────────────────────────
verify() {
  step "Verifying installation"
  local pass=0 fail=0

  for cmd in cargo node npm go; do
    if command -v "$cmd" >/dev/null 2>&1; then
      ok "$cmd"
      ((pass++))
    else
      bad "$cmd not found"
      ((fail++))
    fi
  done

  check_kvm

  if [[ $fail -gt 0 ]]; then
    warn "$fail tool(s) missing — some features may not work"
  else
    ok "All $pass tools verified"
  fi
}

# ── Main ────────────────────────────────────────────────────────
main() {
  banner

  local root
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

  install_deps
  ensure_rust
  build_yeast "$root"
  install_frontend "$root"
  write_config
  verify

  printf "\n${GREEN}${BOLD}✓ Installation complete!${RESET}\n\n"
  printf "  Run the app:  ${CYAN}./run.sh${RESET}\n"
  printf "  Quick test:   ${CYAN}./run.sh test${RESET}\n"
  printf "  Check setup:  ${CYAN}./run.sh doctor${RESET}\n\n"
}

main "$@"
