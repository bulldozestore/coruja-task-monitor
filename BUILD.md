# Building Coruja Task Monitor

Coruja Task Monitor is built using Meson, Cargo, GTK4, Libadwaita, Blueprint, and Flatpak.

## 1. Clone with submodules

```bash
git clone --recursive https://github.com/bulldozestore/coruja-task-monitor.git
cd coruja-task-monitor
```

If already cloned without submodules:

```bash
git submodule update --init --recursive
```

## 2. Flatpak Build (Recommended)

```bash
flatpak-builder --user --force-clean --disable-rofiles-fuse --ccache build-flatpak flatpak/io.github.bulldozestore.CorujaTaskMonitor.json
```

Run in isolation without replacing any existing installation:

```bash
flatpak build --socket=x11 --socket=wayland --socket=session-bus --socket=system-bus --share=ipc --device=all build-flatpak coruja-task-monitor
```

## 3. Native Meson Build

Ensure `gtk4`, `libadwaita-1`, `blueprint-compiler`, `meson`, `ninja`, `rustc`, `cargo`, `clang`, `lld`, and `gettext` are installed, then:

```bash
meson setup builddir
ninja -C builddir
```

## 4. Static Checks and Tests

```bash
cargo fmt --check
glib-compile-schemas --strict --dry-run build-flatpak/files/share/glib-2.0/schemas
desktop-file-validate build-flatpak/export/share/applications/io.github.bulldozestore.CorujaTaskMonitor.desktop
appstreamcli validate --no-net build-flatpak/export/share/metainfo/io.github.bulldozestore.CorujaTaskMonitor.metainfo.xml
```
