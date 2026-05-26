# singboot

singboot is a small desktop launcher for `sing-box`.

It only starts and stops the `sing-box` process launched by this app, stores the core, config, and runtime data paths, and shows the latest runtime log lines from stdout/stderr.

## Run locally

```bash
cargo run
```

## Build

```bash
cargo build --release
```

Windows release artifacts are built by `.github/workflows/windows-release.yml`.
