# Plan 0011. Logitech G915: host mode before lighting

Task: `docs/tasks/0011-g915-host-mode.md`.

## Approach

Add feature 0x8100 (Onboard Profiles) to the G915 lookups. Before each lighting write, read the onboard mode and, if it is 1 (onboard), set 2 (host). Everything else in the lighting path stays as it is (the "Hardware gotchas" are not touched).

## Steps

1. `src/devices/logitech.rs`: constant `FEATURE_ONBOARD: u16 = 0x8100` next to the other feature ids. Field `feat_onboard: u8` in `Logitech`.
2. `find_on`: when `zones` is true, `request(&hid, dev, sw, 0, 0, &FEATURE_ONBOARD.to_be_bytes()).map(|r| r[4]).unwrap_or(0)`; otherwise 0. Add it to the struct literal. Do not add it to the `distinct` consistency check unless it stays trivial (it may be 0).
3. `fn host_mode(&self)`: return if `feat_onboard == 0`. `request(.., feat_onboard, 2, &[])`; on Err log and return. If `r[4] == 1`: log "<id>: onboard mode, switching to host mode", `request(.., feat_onboard, 1, &[0x02])`, log an error if it fails. Never returns an error to the caller.
4. Call `self.host_mode()` at the start of `apply_keys` (before `self.req(5, ...)`) and in `Device::apply` before the SWControl request. `apply` for Static/Off goes through `apply_keys`, so it is called once there; place the second call after the early return. `raw_effect` (test tool) may call it too, as it sends the same SWControl.
5. CLAUDE.md "Hardware gotchas": bullet "G915 in onboard-profile mode (0x8100 mode 1) acknowledges but ignores software lighting; the app sets host mode (2) before each apply (2026-12-03)".
6. `ROADMAP.md`: an item `- [ ] ...` dated 03.12.2026, in Russian, near the G915 items (stage 0 or "Фоном"): G915 не меняла подсветку из приложения в режиме встроенного профиля (0x8100, режим 1); перед каждым применением включается режим хоста; отметить `[x]` после проверки владельцем.
7. Gates: `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`.

## Files likely touched

- `src/devices/logitech.rs`
- `CLAUDE.md`, `ROADMAP.md`

## Tradeoffs

- Check before every apply (one extra read, about 30 ms) against once per find: host mode may be lost on a power cycle that the app does not see; the read is cheap and the lighting paths are not hot (animations are app-drawn only on other devices; G915 breathe/cycle are firmware effects).
- Looking up 0x8100 only in the full search keeps the battery and link polls at their present number of requests.
- Read before write against always writing mode 2: avoids needless writes and gives a log line only when the state really changed.
- Not detecting a quick power cycle is accepted; a watcher would add polling for a rare case.
