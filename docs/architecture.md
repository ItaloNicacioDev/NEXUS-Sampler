# NEXUS Sampler — Documento de Arquitetura Técnica

**Versão:** 0.2 (revisada após ajustes técnicos)  
**Data:** 27/12/2026  
**Status:** Planejamento (pendente de aprovação explícita para Fase 1)

---

## 1. Visão Geral

O NEXUS Sampler é um sampler profissional de instrumentos virtuais, desenvolvido predominantemente em Rust, com arquitetura modular, baixo consumo de recursos e compatibilidade progressiva com bibliotecas Kontakt e outros formatos (SFZ, SF2, WAV, AIFF, FLAC).

O projeto segue o princípio de **não alegar suporte a formatos sem testes reais** e de **não contornar mecanismos de licenciamento** de bibliotecas comerciais.

---

## 2. Princípios Obrigatórios de Engenharia (Atualizados)

1. Não criar interfaces falsas ou funcionalidades apenas visuais.
2. Não declarar suporte a formatos sem testes reais.
3. Não substituir funcionalidades complexas por implementações simplificadas sem documentar limitações.
4. Não comprometer a estabilidade do motor de áudio.
5. Criar testes automatizados para componentes principais (incluindo áudio, estabilidade, memória e simultaneidade).
6. Documentar formatos suportados e limitações.
7. Manter o projeto modular, mas **sem fragmentação excessiva** (crates consolidados).
8. Não baixar bibliotecas comerciais automaticamente.
9. Não implementar mecanismos de quebra de licenciamento.
10. Priorizar código legível, manutenção e desempenho.
11. **Thread de áudio livre de bloqueios:** zero alocações de heap, zero I/O de disco, zero syscalls bloqueantes, zero locks na thread de processamento em tempo real.
12. **Motor de áudio agnóstico de backend:** o mesmo motor serve CPAL (standalone) e NIH-plug (VST3/CLAP).
13. **Streaming desde o início:** cache, pré-carregamento e gerenciamento de memória planejados na arquitetura base, não como refatoração posterior.
14. **Interface padronizada para leitores de formatos:** traits internos estáveis permitem adicionar novos formatos sem alterar o motor principal.

---

## 3. Stack Tecnológica

| Camada | Tecnologia | Justificativa |
|--------|-----------|---------------|
| Linguagem principal | Rust | Segurança de memória, desempenho, concorrência sem data races |
| Áudio (standalone) | CPAL | Backend WASAPI/ASIO no Windows, maduro |
| Plugin VST3/CLAP | NIH-plug | Framework maduro para VST3/CLAP em Rust, suporte a egui |
| Interface (desktop) | egui | GUI imediato-mode, leve, dark theme nativo, sem Electron |
| Interface (plugin) | nih_plug_egui | Adaptador oficial do NIH-plug para egui |
| DSP | fundsp + dasp | Bibliotecas maduras de processamento de sinal digital |
| Decodificação de áudio | **Symphonia** (avaliado) + hound (fallback WAV) | Symphonia amplia suporte para WAV, AIFF, FLAC e outros; hound como fallback específico para WAV PCM |
| Banco de dados local | rusqlite (SQLite, feature `bundled`) | Indexação de bibliotecas, metadados, persistência offline |
| Formato NKI/NKM | Parsing binário custom (NI Container) | Formato proprietário, documentação parcial via comunidade |
| Formato NCW | `ncw` crate (comunidade) | Compressão lossless proprietária da NI |
| Serialização | serde + serde_json | Configurações e metadados |
| Logging | tracing + tracing-subscriber | Observabilidade de produção |
| Comunicação lock-free | crossbeam-channel / atomic-float | Comunicação UI ⇄ áudio sem bloqueios |

### Crates não utilizados (por decisão de design)
- **Electron / navegador embutido:** proibido (seção 8 do briefing)
- **Serviços remotos / nuvem:** proibido (funcionamento 100% offline)
- **JUCE / C++:** mantemos stack 100% Rust para consistência

---

## 4. Arquitetura de Módulos (Consolidada)

O projeto é um **Cargo workspace** com crates consolidados. A fragmentação foi reduzida de 17 para **12 crates**, evitando complexidade desnecessária sem perder modularidade.

```
nexus-sampler/ (workspace root)
├── Cargo.toml
├── crates/
│   ├── nexus-core/              # Tipos compartilhados, traits, erros, Result types
│   ├── nexus-audio-engine/      # Motor de áudio puro (agnóstico de backend): mixer, vozes, ganho, pan, clipping
│   ├── nexus-sample-engine/     # Vozes de sample, streaming, cache, pré-carregamento, gerenciamento de memória
│   ├── nexus-format-readers/    # Traits padronizados (SampleReader, InstrumentReader) + parsers WAV, SFZ, SF2, etc.
│   ├── nexus-kontakt-compat/    # NI Container (NKI/NKM), NCW, NICNT — preparados para futuro
│   ├── nexus-library-manager/   # Indexação SQLite, scan de pastas, biblioteca, favoritos, coleções
│   ├── nexus-midi-engine/       # Entrada MIDI, CC, pitch bend, aftertouch, key switching
│   ├── nexus-dsp-engine/        # Filtros, envelopes ADSR, LFOs, interpolação de samples
│   ├── nexus-effects-engine/    # EQ, compressor, limiter, reverb, delay, chorus, flanger, phaser, distortion, saturation
│   ├── nexus-routing-engine/    # Roteamento de áudio por instrumento, grupo, saída
│   ├── nexus-desktop-app/       # Aplicativo desktop (egui) + backend CPAL
│   ├── nexus-vst3-plugin/       # Plugin VST3/CLAP (NIH-plug) + interface egui
│   ├── nexus-settings/          # Persistência de configurações
│   └── nexus-diagnostics/       # Profiling, health checks, testes de estabilidade, consumo de memória
└── docs/
    ├── architecture.md
    ├── compatibility-matrix.md
    └── implementation-plan.md
```

### Camada de Backend de Áudio

```
┌─────────────────────────────────────────┐
│         Aplicativo / Plugin             │
│   (nexus-desktop-app / nexus-vst3-plugin)│
└──────────────┬──────────────────────────┘
               │
    ┌──────────▼───────────┐
    │  nexus-audio-engine  │  ← Motor de áudio puro (sem CPAL, sem NIH-plug)
    │   (processamento RT) │     - Mixer de vozes
    │                      │     - Controle de buffer e sample rate
    │                      │     - Prevenção de clipping
    └──────────┬───────────┘
               │
    ┌──────────▼───────────┐   ┌──────────▼───────────┐
    │   Backend CPAL       │   │   Backend NIH-plug   │
    │  (standalone app)    │   │  (VST3/CLAP plugin)  │
    │                      │   │                      │
    └──────────────────────┘   └──────────────────────┘
```

O `nexus-audio-engine` expõe uma trait ou API pura que recebe buffers de áudio (`&mut [f32]`) e eventos de controle (note on/off, CC, parâmetros) via canal lock-free. Nenhum backend de áudio está acoplado ao motor.

---

## 5. Interface Interna Padronizada para Leitores de Formatos

Cada formato implementa traits estáveis definidos em `nexus-core` ou `nexus-format-readers`:

```rust
// Exemplo conceitual (detalhes finais em implementação)
pub trait SampleReader {
    fn read_metadata(&mut self) -> CoreResult<SampleMetadata>;
    fn read_pcm_frames(&mut self, buffer: &mut [f32]) -> CoreResult<usize>;
    fn seek(&mut self, frame: u64) -> CoreResult<()>;
    fn sample_rate(&self) -> u32;
    fn channels(&self) -> u16;
    fn total_frames(&self) -> u64;
}

pub trait InstrumentReader {
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition>;
    fn supported_extensions() -> &'static [&'static str];
}
```

Isso permite adicionar NKI, NKM, NCW, SFZ, SF2, WAV, AIFF, FLAC independentemente, sem alterar o motor de áudio ou o sample engine.

---

## 6. Arquitetura de Streaming, Cache e Gerenciamento de Memória

Planejada desde o **início do projeto** (Fase 1), não como refatoração posterior.

### Camadas de Memória

```
┌─────────────────────────────────────┐
│  Instrument Engine (estado lógico)  │
└──────────┬──────────────────────────┘
           │
    ┌──────▼───────┐      ┌──────────────────┐
    │  Sample Pool │─────►│  Memory Manager  │  ← Orçamento de RAM por instrumento
    │  (cache LRU) │      │  (ref counting)  │
    └──────┬───────┘      └────────┬─────────┘
           │                       │
    ┌──────▼───────┐      ┌────────▼────────┐
    │  Pre-load    │      │  Streaming      │
    │  (RAM)       │      │  (disco sob     │
    │  samples     │      │  demanda,       │
    │  curtos      │      │  buffer circular)│
    └──────────────┘      └─────────────────┘
```

### Regras de Carregamento

- **Samples curtos / one-shots:** carregados integralmente em RAM (pré-carregamento configurável).
- **Samples longos / orquestrais / cinemáticos:** streaming direto do disco com buffer circular, nunca carregados integralmente.
- **Nunca carregar bibliotecas inteiras na RAM:** cada instrumento declara seu orçamento de memória; o Library Manager respeita limites configurados pelo usuário.
- **Cache LRU:** amostras pouco usadas são descarregadas automaticamente quando a memória está pressionada.
- **Descarga de instrumentos não usados:** instrumentos inativos liberam RAM.

---

## 7. Thread de Áudio e Modelo de Concorrência

### Thread de Áudio (RT)
- Executada via CPAL (standalone) ou NIH-plug (plugin) com callback de baixo latência.
- Processa buffers em `f32` (32-bit float).

### Operações PROIBIDAS na thread de áudio
| Operação | Motivo | Alternativa |
|----------|--------|-------------|
| Alocação de heap (`Box`, `Vec`, `String`) | Latência imprevisível | Pré-alocar pools no início |
| I/O de disco (leitura de arquivos, banco de dados) | Bloqueio e jitter | Thread de streaming separada + buffer circular |
| Bloqueios (`Mutex::lock`, `std::thread::sleep`) | Prioridade inversion | Estruturas lock-free (`AtomicF32`, ring buffers, `crossbeam-channel`) |
| Syscalls bloqueantes | Travamento de áudio | Assíncrono ou thread de worker |

### Comunicação Áudio ⇄ UI / Controle
- Canais lock-free (`crossbeam-channel` com `try_recv` na thread de áudio).
- Parâmetros de automação via `AtomicF32` ou ring buffer uniproc.
- Comandos de transporte (note on/off, CC, programa) enviados via canal lock-free.

### Gerenciamento de Vozes
- Pool de vozes pré-alocado na inicialização.
- Alocação/liberação de vozes na thread de áudio **sem alocação dinâmica**.
- Controle de polifonia configurável por instrumento.

---

## 8. Banco de Dados e Persistência

- SQLite (via `rusqlite` com feature `bundled`).
- Tabelas: bibliotecas, instrumentos, samples, favoritos, coleções, configurações, uso de memória.
- Indexação incremental — não duplicar conteúdo já indexado.
- Detecção de bibliotecas removidas/movidas (verificação de caminho na inicialização).
- Arquivo do banco: localizável em qualquer unidade (não restrito a C:).

---

## 9. Segurança e Conformidade

- **Não baixar bibliotecas comerciais automaticamente.**
- **Não implementar mecanismos de quebra de licenciamento.**
- **Não remover verificações de licença existentes.**
- **Não usar código proprietário extraído ilegalmente da NI.**
- Instrumentos Kontakt encriptados/DRM-protegidos: detectar e pular, informar o usuário.

---

## 10. Metas de Performance (Configuração de Referência)

- Ryzen 5 5500, 24 GB RAM, Windows 11, Radeon RX 550.
- Baixo consumo ocioso (< 2% CPU, < 300 MB RAM).
- Latência de áudio < 10 ms (buffer 128 samples a 48 kHz).
- Streaming eficiente — não carregar bibliotecas inteiras em RAM.
- Escalável: múltiplas instâncias de instrumentos simultâneas.

---

## 11. Testes e Qualidade

| Tipo de Teste | Escopo | Quando |
|--------------|--------|--------|
| Unitários | Format readers, DSP engine, sample engine, core types | Cada PR |
| Integração | Library manager, routing engine, audio engine | Fase 4+ |
| Áudio (render off-line) | Detecção de clipping, qualidade de reprodução, não-regressão | Fase 1+ |
| Estabilidade | Reprodução contínua por horas, carga/descarga de instrumentos | Fase 7 |
| Memória | Vazamento de memória, crescimento com o tempo, orçamento por instrumento | Fase 4+ |
| Simultaneidade | Múltiplos instrumentos, polifonia alta (128+ vozes), multitimbralidade | Fase 2+ |
| Latência | Medição de xruns, buffer underruns, tempo de resposta MIDI→áudio | Fase 7 |

---

## 12. Próximos Passos Imediatos

1. Apresentar esta arquitetura revisada ao usuário para **aprovação explícita**.
2. Atualizar `compatibility-matrix.md` e `implementation-plan.md` (feitos).
3. Ajustar `Cargo.toml` para 12 crates consolidados.
4. Iniciar Fase 1 apenas após aprovação explícita.
