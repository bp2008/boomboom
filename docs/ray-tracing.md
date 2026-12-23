# The ray tracing experiment

Before the 3D look was made, a throwaway prototype asked whether Rust + Bevy can give BoomBoom ray-traced lighting, real reflections and HDR at 5120x2160 with a small download.  The "game" in it was a stand-in: four old men wander a full-size board and blow things up by themselves.  The game itself has no ray tracing so far.

The prototype is no longer in this branch.  Its source is in the folder `prototype-3d` of commit [eee4095](https://github.com/bp2008/boomboom/tree/eee4095/prototype-3d), and what follows was written for it.

All meshes and textures are generated in code at startup (about 0.6 s). There are no asset files.

## Run

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1 -Run
```

`-NoDlss` builds without the NVIDIA SDK, and `-Dist` makes the small optimized build.

| Key | Action |
| --- | --- |
| 1 | Conventional graphics, no ray tracing |
| 2 - 6 | Ray traced, with DLSS Ultra Performance / Performance / Balanced / Quality / DLAA |
| 7 | Ray traced without the DLSS denoiser (speckled; shows why it is needed) |
| Tab | Swap between conventional and ray traced |
| H, [ ], - = | HDR on/off, HDR peak brightness, white level |
| C | Close-up camera, at a puddle |
| R | ReSTIR (another way of sampling lights) |
| WASD / gamepad, Space / A | Take over player 1, drop a bomb |
| F1, F12, Esc | Hide text, screenshot to `captures/`, quit |

Unattended: `--bench SECONDS` prints frame times per mode, `--shots` saves screenshots, `--modes 1,3`
picks modes. Any wrong option prints the full list.

## DLSS SDK

DLSS needs an RTX card and these files, which are **never committed**. `build.ps1` looks for them in
`%USERPROFILE%\Source\SDKs`:

- `DLSS-310.9.16`: https://github.com/NVIDIA/DLSS, tag v310.9.16 (NVIDIA RTX SDKs License)
- `Vulkan-Headers-1.4.370`: https://github.com/KhronosGroup/Vulkan-Headers
- `libclang-18.1.1`: the `libclang` package from PyPI, installed with `pip --target`

## Results

Ryzen 9 9950X3D2, RTX 5090 (driver 621.47), 5120x2160 fullscreen, HDR on, vsync off, 5 s per mode,
2026-12-22. 165 Hz needs 6.06 ms.

| Mode | Average | 99th percentile |
| --- | --- | --- |
| Conventional | 14.3 ms (70 fps) | 21.8 ms |
| Ray traced, DLSS Ultra Performance | 3.4 ms (299 fps) | 4.1 ms |
| Ray traced, DLSS Performance | 4.9 ms (206 fps) | 5.5 ms |
| Ray traced, DLSS Balanced | 6.0 ms (166 fps) | 6.6 ms |
| Ray traced, DLSS Quality | 7.1 ms (140 fps) | 7.7 ms |
| Ray traced, DLAA | 13.9 ms (72 fps) | 14.7 ms |
| Ray traced, no denoiser | 4.5 ms (223 fps) | 5.2 ms |

Conventional mode is slow because of this prototype's lights, not the card: its GPU passes add up to
about 6 ms. With shadow maps off for flames (`--no-fire-shadows`) the median fell from 15.5 to 5.0 ms,
but some slow frames remained (99th percentile 17.9 ms). It also had a single stall of 250 - 300 ms.

| Size (`-Dist` build) | On disk | Ordinary zip | LZMA |
| --- | --- | --- | --- |
| Game, one .exe | 64.4 MB | 21.5 MB | 13.2 MB |
| DLSS, optional (two DLLs, both needed) | 107.3 MB | 52.4 MB | 38.9 MB |

Without the DLSS files the same .exe still starts and reports that DLSS is missing. For comparison, the
Java version's jar is 40 MB plus a Java runtime.

## What this means for the real game

- HDR works on Windows (PQ output), but only in Bevy's development version, pinned in `Cargo.toml`.
  Bevy's own tone mappers stop at paper white, so `shaders/display.wesl` does that step.
- The ray tracer (Solari) is labelled experimental, and is only presentable with DLSS Ray
  Reconstruction. Without an RTX card the game needs the conventional mode, so that must look good.
- Solari cannot trace skinned (bone-deformed) meshes. Characters built from separate rigid parts, as
  here, work. Skinned ones would need rigid stand-ins for shadows and reflections.
- Particles are not in the ray-traced world. Fire lights the scene through hidden glowing shapes, and
  reflections show those shapes: up close, a fireball reflects as a plain bright blob.
- Not tested: macOS, AMD or Intel graphics, more than one screen.
