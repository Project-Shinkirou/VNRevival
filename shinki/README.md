# VNRevival for ShinkiEMU

The `main` branch follows [Yamato6/VNRevival](https://github.com/Yamato6/VNRevival).
The `shinki` branch includes upstream 76ff308fc4c97952b50e35e0de76e7e8f6829291
(version 1.4.0). It builds one native ABI v4 package named `VNRevival`.
A package is a candidate until a reviewed release is published and cataloged.

| Implementation | Engine family |
| --- | --- |
| `shinki.overflow-adv2.vnr` | Overflow ADV2 |
| `shinki.overflow-adv3.vnr` | Overflow ADV3 |
| `shinki.overflow-mainsys.vnr` | Overflow MAINSYS (GCPackFile) |
| `shinki.overflow-mainsystem.vnr` | Overflow MainSystem |
| `shinki.topcat-tcd3.vnr` | TOPCAT TCD3 |

The immutable ABI directory gives each implementation its own describe, probe
and open callbacks. Explicit choices only try the selected family. Automatic
selection rejects ambiguous matches. The adapter keeps the upstream shell,
VM and save format. The original family and script digest still identify
the save directory under VNRevival/shinki. The Web worker uses the same game
ID under its private vnr/ namespace. Detection reads up to four matching
script members of at most 16 MiB each. TCD3 hashes startup data and script
record headers, so editions differing only in operands may share an ID.

## Local checks

From the repository root, initialize the pinned source dependencies and run:

```sh
git submodule update --init
cd shinki
python -X utf8 prepare.py
cargo test --locked --lib
cargo test --locked --lib --features cooperative
cargo build --locked --lib
node worker-test.mjs
# Windows
python verify.py target/debug/shinki_emu_vnrevival.dll
```

The preparation script copies the seven engine crates and their shared runtime
to ignored build inputs. It resolves VNTools-rs through the pinned submodule
and uses scalar sharpening in the single-threaded browser experiment.
The native release plan lists six standalone targets and two signed-host
inputs. CoreKit stages and verifies the selected Cargo library, notices and
dependency closure. A planned target does not establish platform support.
The Emscripten worker remains a local experiment pending verification of
logical selection and save migration through the browser host.

The tests cover directory lookup, descriptor validation, empty-folder
rejection, pause and PCM timing. No original game data is included.
Actual game playback and save round trips remain unverified.

## Sources and licensing

The upstream MIT license is in the repository root. The adapter derives its
ABI and lease scaffolding from Project-Shinkirou/ShinkiEMU at
51c6144e891b53c9523e5aa97f7c90abedf7f70c (tilefix example, MIT option).
See LICENSE-ShinkiEMU-MIT. The linked SDK is GPL-3.0-only. The adapter build
uses the GPL-3.0-only terms in LICENSE. The CoreKit and VNTools-rs submodules
pin the SDK, fallback Noto Sans JP font and format readers. The build includes
their license notices, including the font's OFL.

## Upstream v1.4.0 detection and checks

VNTools-rs 4d269ed580b5f115ab9cda73145c9e89eda00f16 matches the upstream lock.
Two additional backend owners share existing family IDs on both hosts.

* overflow-adv2: OF_ADV21.INI and PACK/SCRIPT.DAT with the Adv201 layout
  (8-byte inverted trailer and 32-byte index rows) identify the older build.
  Require a parsed OBJ and reject conflicting ADV2/ADV3/MAINSYS markers.
  Pleasure Box uses the ADV2 machine with its own command handlers.
* overflow-mainsystem: PROPERTY.CNF plus module/SCRIPT.mod and SCRIPT.CMP
  under PackFolder (default PACK). Require a parsed XML script. ScriptSystem.mod
  conflicts with the XML marker. Summer Radish Vacation!! uses the XML VM
  and upstream title, CG, scene replay and music screens. The older SCR
  backend remains separate. INI, GRAPHIC, SOUND and VOICE CMP are companions.

These are detection candidates for Manager. No title string is required.
With original media, open the title via the selected family and verify
CG visibility, replay return and music transitions with isolated saves and
a clocked null audio sink. Upstream tests and ABI checks do not establish
game compatibility. No qualifying original sample was available locally.
