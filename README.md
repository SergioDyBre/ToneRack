# ToneRack Standalone — Guitar Rig Pro

Aplicación independiente de escritorio (sin REAPER) construida con motor de audio **100 % nativo en Rust** de baja latencia (`f64` interno) y **42 bloques DSP** inspirados en los pedales, amplificadores, pantallas y efectos más míticos de la historia de la guitarra.

## Catálogo incluido (42 bloques)

* **Dinámica y Tono (5):** Gate Keeper (*ISP Decimator / NS-2*), Dyna Squeeze (*MXR Dyna Comp*), Studio 1176 (*UA 1176 / Cali76*), Cry Envelope (*Mu-Tron III / Cry Baby*), Seven Band EQ (*Boss GE-7*).
* **Saturación, Boost y Fuzz (12):** Green Screamer (*TS808*), Golden Horse (*Klon Centaur*), Dist-One (*Boss DS-1*), Rodent (*ProCo RAT*), Big Pi (*Big Muff Pi*), Round Face (*Fuzz Face*), Cobalt Drive (*Boss BD-2*), Micro Boost (*MXR Micro Amp / EP Booster*), Crown Breaker (*Bluesbreaker / King of Tone*), Chainsaw HM (*Boss MT-2 / HM-2*), Octa Screamer (*Tycobrahe Octavia*), Rangemaster '66 (*Dallas Rangemaster*).
* **Amplificadores (10):** Brit Plexi 100 (*Marshall Plexi*), Brit 800 Lead (*JCM800 2203*), Black Panel Twin (*Fender Twin*), Tweed '59 (*Fender '59 Bassman*), Class-A 30 (*Vox AC30*), Modern Recto (*Mesa Dual Rectifier*), Redline 5150 (*Peavey / EVH 5150*), Hot Rod SLO (*Soldano SLO-100*), Citrus Rocker (*Orange Rockerverb*), Solid Jazz 120 (*Roland JC-120 estéreo*).
* **Pafles / Pantallas (2):** Cab Sim (*1x12 Open, 2x12 Blue, 4x12 Green, 4x12 V30*) y Studio Cab Pro (*6 pantallas + posición de micro + Low Cut + Aire*).
* **Modulación (6):** Aqua Chorus (*Boss CE-2*), Opto Tremolo (*Fender 60s*), Phase 90 (*MXR Phase 90*), Jet Flanger (*MXR M117 / Electric Mistress*), Psyche Vibe (*Shin-Ei Uni-Vibe*), Rotary 147 (*Leslie 147*).
* **Delay y Reverb (7):** Memory Lane (*Deluxe Memory Man*), Tape Echo EP (*Echoplex EP-3*), Crystal Delay (*Boss DD-3 / TC 2290 Ping-Pong*), Spring '63 (*Fender 6G15*), Grand Hall (*Hall estéreo*), Studio Plate 140 (*EMT 140*), Celestial Shimmer (*Shimmer +1 octava*).

## Prestaciones clave
* **Mapa de señal interactivo y cables visuales:** cada unidad muestra su orden (`#1 → #N`), conectores jack, cables **MONO (ámbar)** o **ESTÉREO L/R (cian + ámbar)**, inserción directa con `+` en cualquier cable y arrastre para reordenar.
* **Doble salida de audio simultánea:** monitorización de baja latencia en tus cascos + **Salida Virtual** (VB-Cable) para que tu guitarra entre ya modulada en Audacity, OBS, Discord o cualquier grabadora sin abrir REAPER.
* **12 presets de fábrica** + importación/exportación 100 % compatible con archivos `.rack` de ToneRack para REAPER.
* **Afinador cromático YIN**, **Bypass A/B (Dry/Wet)**, **Grabadora WAV (32-bit float)**, **Reproductor de Backing Tracks (.wav)** y **Riff de prueba** integrado.

---

## Cómo usarlo (Windows, macOS y Linux)
1. Ejecuta `ToneRack` (`ToneRack.exe` en Windows manteniendo `WebView2Loader.dll` en la misma carpeta).
2. Entra en **⚙️ Audio y Cable Virtual** para elegir tu interfaz de guitarra (`USB Audio CODEC`, Focusrite, etc.) y tu salida principal.
3. *(Opcional — para grabar ya modulado en otros programas sin abrir REAPER)*:
   * **Windows:** instala [VB-Cable](https://vb-audio.com/Cable/) ➔ activa la Salida Virtual hacia `CABLE Input` ➔ en Audacity/OBS/Discord elige `CABLE Output`.
   * **macOS:** instala [BlackHole 2ch](https://existential.audio/blackhole/) ➔ activa la Salida Virtual hacia `BlackHole 2ch` ➔ elige `BlackHole 2ch` como entrada en tu grabadora.
   * **Linux (PipeWire / PulseAudio):** crea un dispositivo virtual nativo sin instalar drivers:
     ```bash
     pactl load-module module-null-sink sink_name=ToneRackVirtual
     ```
     y selecciona `ToneRackVirtual` como Salida Virtual.

## Compilar desde código fuente
* **Windows / macOS:**
  ```bash
  cargo test
  cargo build --release
  ```
* **Linux (Ubuntu / Debian):**
  ```bash
  sudo apt install libasound2-dev libgtk-3-dev libwebkit2gtk-4.1-dev pkg-config
  cargo test
  cargo build --release
  ```

Al subir una etiqueta `v1.0.0` a GitHub, el workflow [.github/workflows/release.yml](.github/workflows/release.yml) compila y publica automáticamente los paquetes para **Windows, macOS (Apple Silicon + Intel) y Linux**.
