# App lifecycle tests

Ten tests for each of the three files that start, run and stop Estate, and why each one is worth having.

```sh
cargo test --lib lifecycle
```

## What the tests replace, and why

`App<C>` and `Host<C>` are generic over the context `C`, so the tests inject `FakeCtx` with a `FakeApi` that counts
its calls. No gRPC server is needed. The fakes live in `src/app/test_support.rs`.

**Never emit an event on a normal `Host` in a test.** `Host::new` starts the event dispatcher, and `StateHandler`
writes the real `~/Library/Application Support/estate/state.json` after every event. `idle_host()` avoids that by giving
the host a Tokio runtime that nothing is driving, so the dispatcher never runs.

`Host::new` still *reads* that file. If it contains invalid JSON, these tests will fail.

## `src/app/host.rs`

`Host` owns the long-lived parts: context, clock, worker and event bus.

| # | Test | Why |
|---|---|---|
| 1 | `clock_reports_the_current_utc_time` | The clock returns text, so a format typo compiles fine and shows the wrong time. |
| 2 | `background_clock_runs_until_stopped` | A clock that quits early, or can't be stopped, breaks everything that relies on it. |
| 3 | `stopping_a_clock_interrupts_its_sleep` | Otherwise a 120 s tick could delay quitting by 120 s. |
| 4 | `stopping_one_clock_leaves_the_others_running` | Each `WorkHandle` needs its own token. Sharing one would stop unrelated work. |
| 5 | `block_on_finishes_the_work_before_returning` | Daemon mode relies on it to keep the process alive. |
| 6 | `a_panicking_worker_reports_an_error_and_spares_the_rest` | One bad watcher shouldn't take down the app or fail silently. |
| 7 | `wait_for_shutdown_blocks_until_any_clone_cancels` | Workers are cloned, so a shutdown from any clone has to reach the waiter. |
| 8 | `host_keeps_the_exact_context_it_was_given` | A copied context would have its own API connection and could get out of sync. |
| 9 | `api_calls_go_to_the_injected_context` | Proves dependency injection works: swap `C`, and calls go to the fake. |
| 10 | `host_and_runtime_share_one_event_bus` | With two buses, events would be sent successfully and never arrive. |

## `src/app/native.app.rs`

These test the live `App<C>`, defined in `src/modules/native/[impl].rs` and `src/app/[impl].rs`. This file's own
`NativeHost`, `NativeServices` and so on are unused duplicates of the ones in `src/modules/native/mod.rs`.

| # | Test | Why |
|---|---|---|
| 1 | `a_new_app_has_started_nothing` | Constructing and starting must stay separate, or tests and CLI commands would launch services. |
| 2 | `a_new_app_uses_its_contexts_initial_state` | `C::AppState` belongs to the context. This is why `App` needs no `S` param. |
| 3 | `mode_follows_the_daemon_feature` | The mode decides whether you get a window, and it's chosen by an easily broken `cfg`. |
| 4 | `init_api_makes_no_requests` | Startup should work while the server is down, which daemon mode depends on. |
| 5 | `start_clock_hands_its_handle_to_the_caller` | The caller must keep the handle. If it's dropped, `shutdown` can't stop the worker. |
| 6 | `shutdown_stops_every_worker` | A missed worker keeps running after quit. |
| 7 | `shutdown_is_safe_when_empty_or_repeated` | Quit can arrive twice, for example from the tray and Ctrl+C. |
| 8 | `shutdown_does_not_wait_for_a_stubborn_worker` | `shutdown` only sends a signal, so one stuck worker can't freeze quitting. |
| 9 | `cursor_events_arrive_in_order` | Cursor positions out of order would make the pointer jump. |
| 10 | `context_returns_the_injected_context` | Guards the same single-context rule as host test 8, from the app's side. |

## `src/modules/native/macos/app_macos.rs`

Mostly the translation from raw macOS input into Estate events, plus the macOS `App`.

| # | Test | Why |
|---|---|---|
| 1 | `keyboard_events_keep_their_type_and_key` | Swapping down and up would leave keys stuck and break shortcuts. |
| 2 | `mouse_events_keep_button_and_position` | `x` and `y` are both `f64`, so the compiler can't notice a swap. |
| 3 | `scroll_axes_are_not_swapped` | Same risk: both axes are `i64`. |
| 4 | `an_app_change_wins_over_the_input_kind` | When `frontmost_app` is present, the focus change is the event that matters. |
| 5 | `unsupported_events_are_rejected` | `manager.rs` only emits on `Ok`, so an `Err` is what keeps noise off the bus. |
| 6 | `the_infallible_conversion_uses_unknown` | `From` can't fail, so unsupported input must become `Unknown`, not a real key press. |
| 7 | `events_keep_their_send_time_and_source` | `sent_at` and `timestamp` are easy to confuse, and latency is measured from `sent_at`. |
| 8 | `both_conversions_agree_on_supported_events` | The same mapping is written twice, so the two copies can drift apart. |
| 9 | `swift_json_becomes_an_estate_event` | Covers the boundary with the Swift observer, where renaming a field breaks only at runtime. |
| 10 | `a_mac_app_works_before_the_api_connects` | A disconnected API should return an error, not panic, and `init_daemon` should start nothing. |

## Not covered

- **`run()`, `run_gui()` and `start_app_events()`** need a real event loop on the main thread. Tests run on other threads.
- **`Host::start()` and `init_services()`** replace the live `/tmp/estate.sock`, compile and launch the Swift observer,
  and start a gRPC server. Running them in a test could break an Estate that's already open.
- **Ctrl+C handling** would signal the whole test process.

## Problems found while reading

None of these are fixed or covered by a test.

1. **The host can start twice in daemon mode.** `run()` calls `init_services()`, which calls `host.start()`, and then
   calls `host.start()` again.
2. **The first start's result is discarded** in `src/app/[impl].rs`, so errors are hidden and that worker can't be stopped.
3. **Nothing calls `App::shutdown()`.** The tests show it works, but the app never uses it on quit.
4. **A process ID of `-1` becomes `4294967295`** because of `app.pid as u32`. macOS uses `-1` for "no process".
