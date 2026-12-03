# 0011. Logitech G915: leave the onboard-profile mode before lighting

## Goal

The G915 TKL shows the color RGB Tray sets (steady, per-key, breathe, cycle) even when the keyboard is in its onboard-profile mode.

## Why

Owner report, 2026-12-03: the G915 does not change its lighting from RGB Tray. Read-only probe with `--hid-send` (receiver 046D:C545, slot 1):

- feature 0x8100 Onboard Profiles at index 0x15: getOnboardMode (function 2) answers 1 (onboard mode); getCurrentProfile answers profile 2.
- feature 0x8040 Brightness Control at index 0x14 (getInfo: max 100, 5 steps): brightness was 0 (keyboard dark), 25 after the owner pressed the keyboard's own brightness (sun) button; the keyboard then showed its own onboard effect (breathing).
- The app's 0x8071 SWControl `[01,01]` with zone effects and the 0x8081 per-key writes are all acknowledged, yet the keyboard shows its onboard effect or nothing. The log shows no error.

Not a regression of 0.6.50 or of the config rewrite. Working theory: in onboard mode the firmware acknowledges software lighting and ignores it; G HUB sets host mode (2) on every connect.

## Scope

- `src/devices/logitech.rs`: in `find_on`, only on the full search (`zones` true, not `probe_all`), look up feature 0x8100 and keep its index in a new field `feat_onboard: u8` (0 = absent; `probe_all` leaves 0).
- A helper (`host_mode`) called at the start of `apply_keys` and in `apply` before the SWControl request: if `feat_onboard != 0`, read getOnboardMode (function 2); when the mode byte (`r[4]`) is 1, log "<id>: onboard mode, switching to host mode" and send setOnboardMode (function 1) with `[0x02]`. An error is logged and does not stop the lighting write.
- Safety: only functions 1 (argument 2) and 2 of 0x8100. Never write profiles or call other 0x8100 functions, never touch 0x8040 brightness (the sun button is the user's own control), nothing saved to flash.
- Docs: one bullet in CLAUDE.md "Hardware gotchas"; a done-pending-check item in `ROADMAP.md` (Russian, dated 2026-12-03; `[x]` only after the owner's check).

## Out of scope

- A quick off/on of the keyboard while the user is active is not detected: after a power cycle the color comes back at the next apply (color change, wake, or link loss).
- Reading or changing onboard profiles, brightness control.
- Unit test: no hardware-free logic. The gates (fmt, clippy, tests) must pass.

## Acceptance

- fmt, clippy `-D warnings`, `cargo test --release` pass.
- With the test build the G915 shows the tray's color: pick red, then cyan.
- After power-cycling the keyboard and choosing a color again, it shows the color again.
- The log has "onboard mode, switching to host mode" when the keyboard was in onboard mode, and nothing extra when it was not.

## Owner decision / hardware check

- Hardware check before merge (the owner, on the G915): the steps of Acceptance above. Assumption to confirm: host mode is volatile (the keyboard returns to onboard mode after a power cycle), which is why it is checked before every apply. If it turns out to persist, the check is harmless and can stay.

Architectural decision: none (no ADR needed). The change is in a security-shaped path (`src/devices/**`, what is sent to devices): reviewers should check the list of 0x8100 functions used.
