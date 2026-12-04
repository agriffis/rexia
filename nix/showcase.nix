# `nix run .#showcase`: renders tests/showcase.rs's randomized screenshots against a
# disposable Rex server, with the fonts and programs the shots draw from.
{
  lib,
  writeShellApplication,
  makeFontsConf,
  nix,
  coreutils,
  bashInteractive,
  bat,
  btop,
  cbonsai,
  eza,
  fastfetch,
  git,
  glow,
  hexyl,
  jq,
  neovim,
  python3,
  yazi,
  commit-mono,
  dm-sans,
  geist-font,
  ibm-plex,
  inter,
  iosevka,
  jetbrains-mono,
  lilex,
  maple-mono,
  monaspace,
  rubik,
  victor-mono,
}:
let
  programs = [
    coreutils
    bashInteractive
    bat
    btop
    cbonsai
    eza
    fastfetch
    git
    glow
    hexyl
    jq
    neovim
    python3
    yazi
  ];
  fonts = makeFontsConf {
    fontDirectories = [
      commit-mono
      dm-sans
      geist-font
      ibm-plex
      inter
      iosevka
      jetbrains-mono
      lilex
      maple-mono.truetype
      monaspace
      rubik
      victor-mono
    ];
  };
in
writeShellApplication {
  name = "rexia-showcase";
  runtimeInputs = [
    nix
    coreutils
  ];
  text = ''
    if [[ ! -f Cargo.toml || ! -f flake.nix ]]; then
      echo 'Run this command from the rexia checkout root.' >&2
      exit 1
    fi
    if ! command -v rex >/dev/null; then
      echo 'The showcase needs rex on PATH to run a disposable server.' >&2
      exit 1
    fi

    # Socket paths are limited to about 100 bytes, so keep the server's files short.
    work=$(mktemp -d /tmp/rexia-showcase.XXXXXX)
    server=
    cleanup() {
      if [[ -n $server ]]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
      fi
      rm -rf "$work"
    }
    trap cleanup EXIT

    mkdir -p "$work/home" "$work/run"
    chmod 700 "$work/run"
    HOME="$work/home" XDG_RUNTIME_DIR="$work/run" \
      XDG_STATE_HOME="$work/home/.local/state" XDG_CONFIG_HOME="$work/home/.config" \
      XDG_DATA_HOME="$work/home/.local/share" XDG_CACHE_HOME="$work/home/.cache" \
      rex server run --listen "$work/rex.sock" >"$work/server.log" 2>&1 &
    server=$!
    for _ in $(seq 100); do
      [[ -S $work/rex.sock ]] && break
      sleep 0.1
    done
    if [[ ! -S $work/rex.sock ]]; then
      cat "$work/server.log" >&2
      exit 1
    fi

    export REXIA_TEST_SERVER="$work/rex.sock"
    export REXIA_SHOT_DIR="''${REXIA_SHOT_DIR:-$PWD/target/screenshots}"
    export REXIA_SHOWCASE_SEED="''${1:-''${REXIA_SHOWCASE_SEED:-}}"
    export SHOWCASE_TOOLS="${lib.makeBinPath programs}"
    export SHOWCASE_FONTS="${fonts}"
    [[ -n $REXIA_SHOWCASE_SEED ]] || unset REXIA_SHOWCASE_SEED
    # The dev shell sets its own PATH, so the tools and fonts go on inside it.
    # shellcheck disable=SC2016 # expanded by the inner shell
    nix develop --command sh -c \
      'PATH="$SHOWCASE_TOOLS:$PATH" FONTCONFIG_FILE="$SHOWCASE_FONTS" exec cargo test --locked --release --test showcase -- --nocapture'
  '';
}
