`icon-resource.exe` is a resource-only PE32+ fixture with one 32×32 PNG icon.
It contains no Windows entry point and is never executed. The icon is a
solid RGBA `(30, 100, 220, 255)` square in a single-image ICO container.

To rebuild it, save that icon as `game.ico`, put `1 ICON "game.ico"` in
`game.rc`, and run:

```sh
llvm-rc -no-preprocess /fo game.res game.rc
host=$(rustc -vV | sed -n 's/^host: //p')
"$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld" \
  -flavor link /dll /noentry /machine:x64 /timestamp:0 \
  /out:icon-resource.exe game.res
```
