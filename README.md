# ToneRack Standalone — Guitar Rig Pro

A fast, zero-bloat, **standalone native guitar amp & pedalboard processor** written in **Rust** (`f64` internal DSP precision) for **Windows, macOS, and Linux**.

Play and record with low-latency real-time audio directly from your USB audio interface — no DAW required — or route your already-processed guitar signal straight into **FL Studio, Ableton Live, Cubase, Logic Pro, Audacity, OBS, Discord, or any recording app** via a virtual audio cable.

---

## Download

Grab the latest pre-built standalone binaries from the **[GitHub Releases](https://github.com/SergioDyBre/ToneRack/releases/latest)** page:

* **Windows (x64):** [Download `ToneRack-Windows-x64.zip`](https://github.com/SergioDyBre/ToneRack/releases/latest/download/ToneRack-Windows-x64.zip) — unzip anywhere and double-click `ToneRack.exe` *(keep `WebView2Loader.dll` in the same folder)*.
* **Linux (x64):** [Download `ToneRack-Linux-x64.tar.gz`](https://github.com/SergioDyBre/ToneRack/releases/latest/download/ToneRack-Linux-x64.tar.gz) — extract with `tar -xzf ToneRack-Linux-x64.tar.gz` and run `./ToneRack`.
* **macOS (Apple Silicon):** [Download `ToneRack-macOS-arm64.tar.gz`](https://github.com/SergioDyBre/ToneRack/releases/latest/download/ToneRack-macOS-arm64.tar.gz) � extract with `tar -xzf ToneRack-macOS-arm64.tar.gz` and run `./ToneRack`.

---

## Features

* **42 Analog-Modeled DSP Blocks** (`f64` double-precision, 4× oversampling on nonlinear stages, analytical Yeh & Smith 3rd-order FMV tube tonestacks, power-amp sag, and stereo modulation/reverb):
  * **Dynamics & EQ (5):** Gate Keeper (*ISP Decimator / NS-2*), Dyna Squeeze (*MXR Dyna Comp*), Studio 1176 (*UA 1176 / Cali76 FET Limiter*), Cry Envelope (*Mu-Tron III / Auto-Wah & Fixed Wah*), Seven Band EQ (*Boss GE-7*).
  * **Overdrive, Boost & Fuzz (12):** Green Screamer (*TS808*), Golden Horse (*Klon Centaur*), Dist-One (*Boss DS-1*), Rodent (*ProCo RAT*), Big Pi (*Big Muff Pi*), Round Face (*Fuzz Face*), Cobalt Drive (*Boss BD-2*), Micro Boost (*MXR Micro Amp / EP Booster*), Crown Breaker (*Bluesbreaker / King of Tone*), Chainsaw HM (*Boss MT-2 / HM-2 Parametric Metal*), Octa Screamer (*Tycobrahe Octavia*), Rangemaster '66 (*Dallas Rangemaster*).
  * **Amplifiers (10):** Brit Plexi 100 (*Marshall 1959 Plexi*), Brit 800 Lead (*JCM800 2203*), Black Panel Twin (*Fender Twin Blackface*), Tweed '59 (*Fender '59 Bassman 5F6-A*), Class-A 30 (*Vox AC30 Top Boost*), Modern Recto (*Mesa Dual Rectifier*), Redline 5150 (*Peavey / EVH 5150*), Hot Rod SLO (*Soldano SLO-100*), Citrus Rocker (*Orange Rockerverb*), Solid Jazz 120 (*Roland JC-120 Stereo Clean*).
  * **Speaker Cabinets (2):** Cab Sim (*1×12 Open, 2×12 Blue, 4×12 Green, 4×12 V30*) and Studio Cab Pro (*6 studio cabinets + Mic Axis + Low Cut + Air*).
  * **Modulation (6):** Aqua Chorus (*Boss CE-2*), Opto Tremolo (*60s Optical Tremolo*), Phase 90 (*MXR Phase 90 Script/Block*), Jet Flanger (*MXR M117 / Electric Mistress*), Psyche Vibe (*Shin-Ei Uni-Vibe*), Rotary 147 (*Leslie 147 Dual-Rotor*).
  * **Delay & Reverb (7):** Memory Lane (*Deluxe Memory Man*), Tape Echo EP (*Echoplex EP-3*), Crystal Delay (*Boss DD-3 / TC 2290 Ping-Pong*), Spring '63 (*Fender 6G15 Spring Tank*), Grand Hall (*Stereo Hall*), Studio Plate 140 (*EMT 140 Plate*), Celestial Shimmer (*+1 Octave Ambient Shimmer*).
* **Visual Signal Chain & Patch Cables:** Numbered slots (`#1 → #N`), physical jack sockets, automatic **MONO (amber)** to **STEREO L/R (cyan + amber)** cable indicators, `+` inline cable insert, drag-and-drop reordering, and instant **A/B Dry/Wet Bypass**.
* **Dual Simultaneous Audio Output:**
  1. **Primary Monitor Output:** Low-latency real-time monitoring to your headphones/speakers.
  2. **Virtual Output Routing:** Mirror your processed guitar signal simultaneously to a virtual audio cable (**VB-Cable** on Windows, **BlackHole** on macOS, **PipeWire/PulseAudio** on Linux) so **FL Studio, Ableton, Cubase, Audacity, OBS, or Discord** receive the modulated guitar directly as an input.
* **Built-In Guitarist Tools:**
  * High-precision **YIN Chromatic Tuner** with silent *Mute* mode.
  * **1-Click 32-bit Float WAV Recorder** (`Grabaciones/`).
  * **Backing Track WAV Player** with loop & volume control (optionally excluded from Virtual Output so your DAW records clean modulated guitar only).
  * **Built-In Test Riff Generator** (Karplus-Strong dry guitar synth) to audition any rig without plugging in a guitar.
* **12 Factory Presets + Portable `.rack` Presets:** Save, share, and import human-readable `.rack` preset files.

---

## Using ToneRack with Any DAW or App (FL Studio, Ableton, OBS, Audacity, Discord)

1. Launch **ToneRack** (`ToneRack.exe` on Windows — keep `WebView2Loader.dll` in the same folder).
2. Click **⚙️ Audio y Cable Virtual** and choose your guitar interface (e.g., `USB Audio CODEC`, Focusrite, Behringer) as **Input** and your headphones/speakers as **Primary Output**.
3. To send your modulated guitar directly into **FL Studio, Ableton, Audacity, OBS, or Discord**:
   * **Windows:** Install free [VB-Cable](https://vb-audio.com/Cable/) → enable **Virtual Output** to `CABLE Input` in ToneRack → select `CABLE Output` as your mixer/mic input in FL Studio, OBS, or Audacity.
   * **macOS:** Install free [BlackHole 2ch](https://existential.audio/blackhole/) → enable **Virtual Output** to `BlackHole 2ch` → select `BlackHole 2ch` as input in Logic, Ableton, FL Studio, or OBS.
   * **Linux (PipeWire / PulseAudio):** Create a native virtual sink (no third-party drivers required):
     ```bash
     pactl load-module module-null-sink sink_name=ToneRackVirtual
     ```
     Then select `ToneRackVirtual` as your Virtual Output.

---

## Building from Source

* **Windows / macOS:**
  ```bash
  cargo test
  cargo build --release
  ```
* **Linux (Ubuntu / Debian):**
  ```bash
  sudo apt install libasound2-dev libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev pkg-config
  cargo test
  cargo build --release
  ```

---

## Releases

Pushing a version tag (e.g., `v1.0.0`) automatically triggers [`.github/workflows/release.yml`](.github/workflows/release.yml) to build and publish ready-to-run packages for:
* **Windows x64** (`ToneRack-Windows-x64.zip`)
* **macOS Apple Silicon** (`ToneRack-macOS-arm64.tar.gz`)
* **macOS Intel** (`ToneRack-macOS-x64.tar.gz`)
* **Linux x64** (`ToneRack-Linux-x64.tar.gz`)

---

## License

MIT
