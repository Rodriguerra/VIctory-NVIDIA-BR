<div align="center">

# VIctory-NVIDIA-BR

**Camada de tradução e compatibilidade nativa para títulos Xbox Series no Windows (GPU NVIDIA)**
*Fork brasileiro otimizado do [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) — edição Super-Foxhound `r32`*

[![Build](https://img.shields.io/badge/build-Super--Foxhound%20r32-00b894?style=for-the-badge)](SUPER-FOXHOUND.md)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue?style=for-the-badge)](LICENSE)
[![Platform: Windows x64](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6?style=for-the-badge)](https://github.com/Rodriguerra/VIctory-NVIDIA-BR)
[![GPU: NVIDIA RTX](https://img.shields.io/badge/NVIDIA-RTX%2020%20%2F%2030%20%2F%2040%20%2F%2050-76B900?style=for-the-badge)](SUPER-FOXHOUND.md)

**Mais desempenho em CPU/GPU, tradução Wave32 refinada para NVIDIA e launcher interativo em 1 clique.**

[Como Usar (3 Passos)](#-como-usar-em-3-passos) •
[Diferenciais](#-diferenciais-da-edição-r31) •
[Frame Generation](#-frame-generation-por-gpu) •
[Atalhos](#-atalhos-em-execução) •
[Compilar com PGO](#-compilar-do-zero-com-pgo--fat-lto) •
[Solução de Problemas](#-solução-de-problemas)

</div>

---

> [!IMPORTANT]
> **Política do projeto:** este repositório contém **exclusivamente** código-fonte open-source (licença **GPL-3.0**) de tradução HLE/D3D12/DXIL e scripts de inicialização. **Nenhum arquivo proprietário, binário de terceiros, firmware, chave ou SDK (NVIDIA Streamline / AMD FidelityFX)** faz parte deste repositório — o usuário fornece sua própria mídia local e baixa os SDKs oficiais diretamente da NVIDIA e da AMD.

---

## 🚀 Como Usar em 3 Passos

### Passo 1 — Obtenha o projeto (ou o binário nas Releases)
- **Sem compilar:** baixe o `victory.exe` na aba **[Releases](https://github.com/Rodriguerra/VIctory-NVIDIA-BR/releases)** e coloque na raiz da pasta (ou em `target\release\victory.exe`).
- **Compilando para a sua CPU (mais desempenho):** veja [Compilar com PGO](#-compilar-do-zero-com-pgo--fat-lto).

### Passo 2 — Abra [`JOGAR-BR.cmd`](JOGAR-BR.cmd)
O launcher interativo automatiza toda a configuração inicial:
1. Abre o seletor de arquivos do Windows na primeira execução para apontar o executável local do seu título (o caminho fica salvo apenas no seu `victory.toml`, ignorado pelo Git).
2. Verifica se os SDKs oficiais de **DLSS** (`Get-NVIDIA-DLSS.cmd`) e **FSR 3 Frame Generation** (`Get-AMD-FSR.cmd`) estão presentes e baixa dos repositórios oficiais caso faltem.
3. Permite escolher o perfil ideal para sua GPU com 1 tecla:

| Opção no `JOGAR-BR.cmd` | Perfil | Indicação |
| :---: | :--- | :--- |
| **`[1]`** | **Series X (`1080p → 1440p`) + DLSS Quality + FSR 3 FG 2x** | ⭐ **RTX 20 / 30 com 12 GB+ VRAM** (ex.: RTX 3060 12 GB, 3080, 3090) |
| **`[2]`** | **Series X (`1080p → 1440p`) + DLSS Quality + DLSS FG 2x** | ⭐ **RTX 40 / 50** (DLSS Frame Generation nativo) |
| **`[3]`** | **Series X (`1080p → 1440p`) + DLSS Quality puro** | Sem Frame Gen (menor latência / medição de FPS nativo) |
| **`[4]`** | **Series S + DLSS Quality + FSR 3 FG 2x** | ⭐ **GPUs de 8 GB VRAM** (ex.: RTX 3060 Ti, RTX 3070, RTX 4060) |
| **`[5]`** | Baixar SDKs oficiais (NVIDIA DLSS + AMD FSR 3) | Setup inicial / atualização de DLLs |
| **`[6]`** | Compilar com **PGO + Fat LTO** (`-C target-cpu=native`) | Otimização máxima específica para a sua CPU |

### Passo 3 — Primeira execução
No primeiro carregamento de uma cena 3D, os shaders DXIL/PSO são compilados e salvos no cache local (`%LOCALAPPDATA%\victory\cache`). Nas execuções seguintes o início é bem mais rápido.

---

## ⚡ Diferenciais da Edição `r32`

Baseado no `trustno1-coder/VIctory-NVIDIA` (`568c5e5`), reunindo otimizações de baixo nível e PRs validados para arquitetura NVIDIA:

| Área | Otimização / Correção | Impacto |
| :--- | :--- | :--- |
| **Build & Alocador** | **Fat LTO + `codegen-units=1` + PGO + `mimalloc`** | Redução expressiva no tempo de CPU por frame sem alterar qualidade gráfica |
| **Hot Path Zero-Alloc** | `Deferred::clear_reusing()`, `Batch::refresh_front()` sem `Mutex`, `FastMap`, `wide_each_chunked` | Menos pressão no alocador e refreshes paralelos ~4× mais rápidos |
| **Shaders Wave32 (NVIDIA)** | Lowering wave-wide de culling (`24556e2`), skip de SSR instável (`d148613`), provas LDS Wave32 (`#1773`), `pixel mask` em mesh shaders (`#1904`), subtração atômica LDS via CAS (`#1939`) | Maior fidelidade em GPUs de 32 lanes (folhagem, água, *light probes*, partículas de clima e reflexos) |
| **Composição & Cores** | Leitura sRGB como UNORM (`#1668`), composição de 2 planos no formato real da cena (`#1709`) e `VICTORY_BAKE_SETTLE` (`#1912`) | Preserva fidelidade de cores, elimina *banding* 8-bit e ruído colorido em bakes |
| **Memória & Texturas** | `VICTORY_DUE_INDEX=1` (`#1497`), `VICTORY_SHARED_ZEROS` (`#1588`), `VICTORY_ROOM_REAL` (`#1888`), `VICTORY_ALIAS_TARGETS=0`, `VICTORY_BURY_LAG=8` | Fila de texturas em `O(\|due\|)`, buffer único de zeros na VRAM, margem real contra `DEVICE_REMOVED` e reciclagem rápida de descritores |
| **CPU / Faults / Present** | `OPEN_DONE` sem `VirtualQuery` (`#1908`), skip de planos lineares inalterados (`#1909`), `land()` assíncrono, `VICTORY_SUBMIT_FRAMES=2`, `VICTORY_INDIRECT_MERGE=1`, fix `Alt+Enter` FSR 3 (`#1132`) | Menos stalls no *Present*, menos re-uploads redundantes e maior aproveitamento da GPU |

Para detalhes técnicos completos e lista de commits/PRs, consulte **[SUPER-FOXHOUND.md](SUPER-FOXHOUND.md)**.

---

## 🎮 Frame Generation por GPU

| GPU | Frame Generation recomendado | Observações |
| :--- | :--- | :--- |
| **RTX 40 / RTX 50** | **DLSS Frame Generation** (`[2]`) | 2x na RTX 40; até 6x na RTX 50 (requer HAGS ativado no Windows) |
| **RTX 20 / RTX 30** | **AMD FSR 3 Frame Generation 2x** (`[1]` ou `[4]`) | Funciona em conjunto com DLSS Quality; até 2x |
| **Outras GPUs (sem DLSS)** | **AMD FSR 3 Frame Generation 2x** | Utilize o perfil **Series S** (`[4]`) |

---

## ⌨️ Atalhos em Execução

| Tecla | Função |
| :---: | :--- |
| **`F1`** | Menu de configuração em tela (Perfil de console, Resolução, DLSS, Frame Gen, Ray Tracing) |
| **`F2`** | Alterna o indicador **WHAT LIMITS FPS** (mostra gargalo de CPU vs GPU em tempo real) |
| **`F3`** | Painel de telemetria compacto (FPS, resolução, upscaler, Frame Gen) |
| **`F7` / `F8`** | Libera manualmente cópias ociosas de texturas na memória RAM |

---

## 📋 Requisitos Recomendados

- **SO:** Windows 10 x64 (19041+) ou Windows 11 x64
- **RAM:** **32 GB** (mínimo 16 GB)
- **Arquivo de Paginação (Pagefile):** **32–40 GB** em SSD (evita alertas de `host memory pressure` por limite de *commit* do Windows)
- **GPU:** NVIDIA RTX com driver recente (12 GB+ recomendado para Series X; 8 GB usar Series S)
- **Resizable BAR (ReBAR):** recomendado ativado na BIOS

---

## 🛠️ Compilar do Zero (com PGO + Fat LTO)

### Pré-requisitos
1. [Rust](https://rustup.rs/) (o script instala `llvm-tools` automaticamente).
2. **Visual Studio Build Tools** (*Desenvolvimento para desktop com C++* + *Windows SDK*).

### Compilação rápida (nativa para sua CPU)
```powershell
$env:RUSTFLAGS = "-C target-cpu=native"
cargo build --release --locked -p victory
```

### Compilação máxima com PGO + Fat LTO
Pelo menu **`JOGAR-BR.cmd` → opção `[6]`**, ou via PowerShell:
```powershell
# Fluxo guiado: compila instrumentado -> executa 1-2 min para perfilamento -> mescla -> gera binário final
.\scripts\build-pgo.ps1 -Phase all -Exe "C:\caminho\para\titulo.exe"

# Recompilar reaproveitando target\pgo-data\merged.profdata já coletado:
.\scripts\build-pgo.ps1 -Phase use
```

---

## 🔧 Solução de Problemas

- **Aviso `host memory pressure` ou streaming lento de texturas:** aumente o **Pagefile** do Windows para **32–40 GB** e feche aplicativos pesados em segundo plano.
- **DLSS / FSR 3 não ativou:** execute a opção **`[5]`** do `JOGAR-BR.cmd` (ou `Get-NVIDIA-DLSS.cmd` e `Get-AMD-FSR.cmd`).
- **Erro ou fechamento inesperado:** verifique os logs em `%LOCALAPPDATA%\victory\logs\`.
- **Artefatos ou falta de VRAM em placas de 8 GB:** use o perfil **Series S (`[4]`)** no `JOGAR-BR.cmd`.

---

## 🙏 Créditos e Licença

- **Projeto upstream:** [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)
- **Contribuições integradas:** `skornuta/victory-memory-stack`, `readmet3xt-lab/foxhound` (PRs `#1888`, `#1908`, `#1909`), autores dos PRs `#1132`, `#1497`, `#1668`, `#1709`, `#1773`, `#1904` e toda a comunidade registrada no histórico Git.
- **Licença:** [GNU General Public License v3.0](LICENSE).
