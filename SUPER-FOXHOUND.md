# VIctory-NVIDIA-BR — Super-Foxhound (`r32`)

Fork brasileiro otimizado do [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) focado em **máximo FPS e estabilidade visual/texturas em GPUs NVIDIA** (testado em **Ryzen 5 5600X + RTX 3060 12 GB + ReBAR + 32 GB RAM**) sem perda de qualidade gráfica.

Para guia rápido de instalação e uso com o launcher interativo (`JOGAR-BR.cmd`), veja o **[README.md](README.md)**.

Licença: **GPL-3.0-or-later** (herdada do projeto upstream). **Nenhum arquivo proprietário de jogo, firmware, chave ou SDK (NVIDIA Streamline / AMD FidelityFX) faz parte deste repositório.**

---

## Principais melhorias sobre o upstream (`568c5e5`)

### Compilação e Alocador
- **`mimalloc`** como alocador global em `apps/victory/src/main.rs` (`#[global_allocator]`).
- **Fat LTO + `codegen-units = 1`** no `[profile.release]` (mantendo `panic = "unwind"` onde `catch_unwind` é exigido).
- **Suporte nativo a PGO (Profile-Guided Optimization)**:
  - Feature `pgo-gen` em `victory-hle` que chama `__llvm_profile_write_file()` imediatamente antes de `TerminateProcess` no encerramento do processo (garantindo flush completo dos arquivos `.profraw`).
  - Script automatizado [`scripts/build-pgo.ps1`](scripts/build-pgo.ps1) (Thin LTO rápido na coleta + Fat LTO + `codegen-units=1` + `-C target-cpu=native` no binário final).

### Engine / CPU / Memória (`victory-gpu` & `victory-shader`)
- **Zero-alloc no hot path**:
  - `Deferred::clear_reusing()` no `HostList::reset()` preservando capacidade dos vetores e mapas entre centenas de resets por frame.
  - `Batch::refresh_front()` sem `Mutex` nem alocações intermediárias (escrita direta em slice + reuso de `self.ranges` + stack `[u64; 2]`).
  - `FastMap` (`AddressHash`) nos mapas quentes de descritores, texturas e buffer sweep.
  - `wide_each_chunked` em chunks de 64 itens com lock único de `JournalGuard` por lote.
- **`land()` assíncrono** despachado para a thread `victory-late-wait` (com backpressure e `land()` dentro de `settle_for_fence()` para reciclagem garantida de slots dinâmicos).
- **`VICTORY_HOST_FLOAT=7`** (`MAX_MIN | LEGACY | MED3`) para usar instruções nativas `FMNMX`/`FMUL` em GPUs NVIDIA mantendo `FRACT` exato (incluído na chave do shader cache).
- **PRs upstream integrados e validados**:
  - **#1939**: subtração atômica em *group memory* (LDS) via loop *compare-exchange* na NVIDIA (resolve `E_OUTOFMEMORY` do driver em compute shaders de partículas de clima).
  - **#1912**: `VICTORY_BAKE_SETTLE` (aguarda *flights* pendentes antes do *decoration bake* ler constantes na CPU, evitando ruído colorido).
  - **#1909**: pula re-upload de planos lineares R8 inalterados (`VICTORY_PLANE_SAME`) + leitura lockless-first (`VICTORY_PLANE_PIN`).
  - **#1908**: bitset `OPEN_DONE` no `watch.rs` eliminando chamadas pesadas a `VirtualQuery` no *write-fault wait*.
  - **#1904**: preserva `pixel masks` (`OMSetSampleMaskX`) ao linkar *mesh shaders* grandes.
  - **#1888**: guarda margem real de 256 MiB de VRAM no `room()` (`VICTORY_ROOM_REAL`, protege contra `DXGI_ERROR_DEVICE_REMOVED`).
  - **#1773**: provas de segurança LDS para Wave32 (recupera tradução exata de água e *light probes* em NVIDIA).
  - **#1709 + #1668**: composição de 2 planos no formato real da cena (sem banding 8-bit) e leitura correta de planos sRGB como UNORM.
  - **#1588**: `VICTORY_SHARED_ZEROS` — buffer único compartilhado de zeros na VRAM para primeiras cópias e novos mips de textura (sem upload buffer por textura).
  - **#1497**: indexação da fila de texturas por frame em `O(|due|)` (`VICTORY_DUE_INDEX=1`), reduzindo drasticamente contenção de mutex na RTX 3060 12 GB.
  - **#1132**: bloqueia `Alt+Enter` exclusive fullscreen no swap chain do FSR 3.

### Perfil de execução (`scripts/play-foxhound.ps1`)
- Tunado para GPUs NVIDIA de 12 GB + ReBAR (`VICTORY_CARD_BUFFERS_MB=1536`, `VICTORY_WINDOWS_BAR_MB=1024`, `VICTORY_WAIT_RESIDENT=textures`, `VICTORY_BURY_LAG=8`, `VICTORY_LATE_WAIT_LISTS=256`, `VICTORY_SUBMIT_FRAMES=2`, `VICTORY_INDIRECT_MERGE=1`, `VICTORY_ALIAS_TARGETS=0`, `VICTORY_AMBIENT_SPECULAR=0`).

---

## Como compilar e usar

### 1. Pré-requisitos
- Windows 10/11 x64
- [Rust](https://rustup.rs/) (`rustup component add llvm-tools` é instalado automaticamente pelo script PGO)
- Visual Studio Build Tools (C++ / Windows SDK)
- Arquivos oficiais de upscaling/framegen (baixados dos repositórios oficiais pelos scripts do projeto):
  - `Get-NVIDIA-DLSS.cmd` (NVIDIA Streamline)
  - `Get-AMD-FSR.cmd` (AMD FidelityFX FSR 3 — para Frame Gen 2x em RTX 20/30)
- **Dica de memória virtual (Windows)**: para sistemas com 32 GB de RAM, recomenda-se manter o *Pagefile* do Windows com folga (32–40 GB) para evitar avisos falsos de `host memory pressure` por limite de *commit*.

### 2. Compilar (Release padrão)
```powershell
$env:RUSTFLAGS = "-C target-cpu=native"
cargo build --release --locked -p victory
```

### 3. Compilar com PGO + Fat LTO (máximo FPS)
```powershell
# Fluxo completo: compila instrumentado -> executa 1-2 min para perfilamento -> faz merge -> compila binário final
.\scripts\build-pgo.ps1 -Phase all -Exe "C:\caminho\para\titulo.exe"

# Ou para recompilar reutilizando target\pgo-data\merged.profdata já coletado:
.\scripts\build-pgo.ps1 -Phase use
```

### 4. Jogar
```powershell
# Series X (1080p -> 1440p) + DLSS Quality + FSR 3 Frame Gen 2x
.\scripts\play-foxhound.ps1 -Exe "C:\caminho\para\titulo.exe" -Build release -Res 1080to1440 -Dlss quality -FrameGen -FgType fsr -FrameGenX 2 -Fps 60

# Series X + DLSS Quality puro (sem Frame Gen)
.\scripts\play-foxhound.ps1 -Exe "C:\caminho\para\titulo.exe" -Build release -Res 1080to1440 -Dlss quality -NoFrameGenReady -IgnoreMenu -Fps 60
```

Atalhos em jogo: **`F1`** (menu), **`F2`** (*WHAT LIMITS FPS*), **`F3`** (telemetria), **`F7`/`F8`** (limpar cópias de textura em RAM).

---

## Créditos
- Projeto base: [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)
- Stack de memória e contribuições da comunidade: `skornuta/victory-memory-stack`, `readmet3xt-lab/foxhound` (PRs `#1908`, `#1909`) e demais contribuidores listados no histórico Git.
