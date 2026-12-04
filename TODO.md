# Deferred work

These are future tasks and considerations; none are being implemented yet.

- [ ] Implement QR-code device pairing (`client.pair_device`). This is a required
  parity feature, not a Linux exclusion. Manually adding a host remains a
  workaround, not a replacement for pairing.

- [ ] Choose an update strategy for the release packages. Rerunning the install
  script updates them today; consider hosting apt, dnf, and pacman repositories
  or an AUR package so system updates include rexia, and AppImage update
  information. Keep in-app update work deferred for now.
- [ ] Consider optional custom themes as an override of Noctalia's live theme,
  while retaining Noctalia-following behavior as the default. Decide the theme
  format, import support, and behavior without Noctalia before implementation.
