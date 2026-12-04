# Changelog

All notable changes to rexia are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and rexia adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-04

### Fixed

- Opening a forwarded `localhost` link keeps `localhost` in the address instead
  of switching to `127.0.0.1`, so cookies and sign-in redirects for `localhost`
  still apply.

## [0.1.0] - 2026-12-04

### Added

- First release: a native Linux client for Rex servers on API revisions 8 to 18,
  laid out like Rex for Mac.
- Sessions, tabs, split and floating panes, and the sidebar's Sessions and
  Activity views, on this computer's server and on hosts over SSH.
- 104 of Rex for Mac's 116 actions under the same names, so `init.lua`
  bindings and `rex do` reach rexia too.
- Noctalia's palette, corner radius, borders and fonts, or one of Ghostty's
  themes, or a Ghostty or iTerm theme you import.
- Port forwarding, with polkit approval for privileged local ports.
- Copy Mode, the command palette, Quick Look, file links and cursor shaders.
- Packages for Debian, Ubuntu, Fedora, openSUSE and Arch Linux, and an AppImage,
  for x86_64 and aarch64, installed with `curl -fsSL https://rexia.app/install.sh | sh`.

[unreleased]: https://github.com/hackrdotsh/rexia/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/hackrdotsh/rexia/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/hackrdotsh/rexia/releases/tag/v0.1.0
