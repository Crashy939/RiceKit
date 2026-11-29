# GUI architecture

`crates/ricekit-gui` is a separate workspace package. It depends on the shared
`ricekit` library and never parses CLI output.

```
ricekit (library + ricectl binary)
        ^
        | shared typed API
ricekit-gui (GTK4 binary)
```

Modules:

- `main.rs`: GTK application lifecycle
- `app.rs`: window, StackSidebar navigation, pages, CSS, dialogs
- `prefs.rs`: GUI-only presentation preferences
- `worker.rs`: background threads sending typed events over `async_channel`
- `lib.rs`: headless presentation-model helpers (preview limits, metadata
  sanitization) with unit tests; contains no GTK types

Blocking work (verification, import, export, apply, rollback, recovery,
catalog sync, download, dependency checks, diagnostics) runs off the GTK main
thread. Results are delivered through an unbounded async channel consumed by
`glib::spawn_future_local`, so widgets are only touched on the UI thread.

Authoritative state remains in the engine: library registry, state.toml,
transactions, trust store, dependency inventory and rotation state. UI
preferences store only page, window size, theme and presentation options.

Build-time capabilities are queried from the engine (`cfg!` gates exposed by
worker/status functions), never inferred from GUI settings.
