# NEXUS Sampler — Plano de Implementação por Fases

**Versão:** 0.2 (revisada após ajustes técnicos)  
**Data:** 27/12/2026  
**Status:** Planejamento (pendente de aprovação explícita para Fase 1)

---

## Visão Geral das Fases

| Fase | Objetivo | Entregas Principais |
|------|----------|---------------------|
| 0 | Pesquisa e planejamento | Arquitetura, matriz de compatibilidade, plano (este documento) |
| 1 | Fundação | Workspace (16 crates), motor de áudio agnóstico, Symphonia/hound, WAV, MIDI, streaming/cache desde o início, primeiro instrumento |
| 2 | Sampler | Mapeamento, velocity layers, round robin, articulações, multitimbralidade, streaming de samples, polifonia |
| 3 | Formatos | SFZ, SF2, preparação para NKI/NKM/NCW, testes com bibliotecas legítimas |
| 4 | Library Manager | Indexação SQLite, organização, favoritos, coleções, persistência, gerenciamento de memória |
| 5 | Recursos profissionais | Efeitos, mixer, roteamento, modulação, automação |
| 6 | Integração DAW | Plugin VST3 (implementação custom, raw C exports — não NIH-plug), Ableton Live, múltiplas saídas |
| 7 | Otimização | Profiling, testes de estresse, latência, estabilidade, memória, simultaneidade |
| 8 | Migração da interface | POC WebView2 no VST3, contrato de comunicação, UI compartilhada Tauri 2 + Svelte 5 + TypeScript + Tailwind CSS (Standalone + VST3) |

---

## Fase 1 — Fundação

**Objetivo:** Estabelecer a base técnica — motor de áudio puro agnóstico de backend, decodificação de áudio (Symphonia + hound), MIDI, streaming/cache/gerenciamento de memória desde o início, primeiro instrumento tocável.

### Entregas

1. **Estrutura do Cargo workspace (12 crates consolidados)**
   - `nexus-core` — tipos compartilhados, traits padronizados para leitores de formatos (`SampleReader`, `InstrumentReader`), erros.
   - `nexus-audio-engine` — motor de áudio puro (sem CPAL, sem NIH-plug): mixer, vozes, ganho, pan, prevenção de clipping, controle de buffer/sample rate.
   - `nexus-sample-engine` — vozes de sample, streaming, cache LRU, pré-carregamento, gerenciamento de memória por instrumento.
   - `nexus-format-readers` — parsers de formatos de áudio e instrumentos usando traits padronizados.
   - `nexus-kontakt-compat` — NI Container (NKI/NKM), NCW, NICNT — preparados para futuro (estrutura vazia/stub inicialmente).
   - `nexus-library-manager` — indexação SQLite, scan de pastas, biblioteca.
   - `nexus-midi-engine` — entrada MIDI, parsing de mensagens.
   - `nexus-dsp-engine` — filtros, envelopes ADSR, LFOs, interpolação.
   - `nexus-effects-engine` — cadeia de efeitos (estrutura base).
   - `nexus-routing-engine` — roteamento de áudio (estrutura base).
   - `nexus-desktop-app` — aplicativo desktop (egui) + backend CPAL.
   - `nexus-vst3-plugin` — plugin VST3/CLAP (NIH-plug) + interface egui.
   - `nexus-settings` — persistência de configurações.
   - `nexus-diagnostics` — profiling, health checks, testes de estabilidade.

   (Crates de suporte: `nexus-settings`, `nexus-diagnostics` mantidos separados para clareza.)

2. **Motor de áudio (agnóstico de backend)**
   - API pura que recebe `&mut [f32]` e eventos de controle via canal lock-free.
   - Mixer de vozes com ganho individual e pan.
   - Prevenção de clipping (limiter suave ou soft-clip).
   - Controle de buffer e taxa de amostragem configurável.
   - **Zero alocações de heap, zero I/O de disco, zero locks na thread de áudio.**

3. **Backends de áudio**
   - **CPAL:** usado apenas pelo `nexus-desktop-app` (standalone).
   - **NIH-plug:** usado apenas pelo `nexus-vst3-plugin` (VST3/CLAP).
   - Ambos acionam o mesmo `nexus-audio-engine`.

4. **Decodificação de áudio**
   - **Symphonia** como decoder principal para WAV, AIFF, FLAC.
   - **hound** como fallback específico para WAV PCM (se Symphonia não cobrir algum edge case).
   - Abstração via trait `SampleReader` em `nexus-format-readers`.

5. **MIDI**
   - Recepção de mensagens MIDI (note on/off, CC, pitch bend, aftertouch).
   - Mapeamento de nota → frequência (A4 = 440 Hz, temperamento igual).
   - Canal lock-free para entrega na thread de áudio.

6. **Streaming, cache e gerenciamento de memória (desde o início)**
   - Pool de vozes pré-alocado.
   - Buffer circular para streaming de samples longos.
   - Cache LRU para samples curtos.
   - Pré-carregamento configurável (percentual da biblioteca em RAM).
   - Orçamento de memória por instrumento.
   - Thread de streaming separada da thread de áudio.

7. **Primeiro instrumento funcional**
   - Um sample WAV mapeado para todo o teclado.
   - Note on/off via MIDI ou teclado virtual.
   - Ajuste de volume básico.
   - Reprodução sem glitches (xruns) em buffer 128 samples @ 48 kHz.

### Critérios de Aceitação
- [ ] Workspace compila com 12 crates consolidados.
- [ ] `nexus-audio-engine` não depende de CPAL nem NIH-plug.
- [ ] Aplicativo desktop abre e exibe janela vazia com backend CPAL.
- [ ] Áudio toca sem glitches (xruns) em buffer 128 samples @ 48 kHz.
- [ ] Note MIDI dispara reprodução de sample WAV (via Symphonia/hound).
- [ ] Nenhuma alocação na thread de áudio (verificado por inspeção de código e testes).
- [ ] Streaming de sample longo não trava a interface (buffer circular).
- [ ] Testes unitários para format readers, sample engine, audio engine.
- [ ] Testes de áudio (render off-line, detecção de clipping).
- [ ] Teste de consumo de memória (não há crescimento ilimitado).
- [ ] Teste de processamento simultâneo (múltiplas vozes).

---

## Fase 2 — Sampler

**Objetivo:** Transformar o reprodutor de sample simples em um sampler profissional com mapeamento, camadas, articulações e controle de polifonia.

### Entregas

1. **Mapeamento de samples (zonas de teclado)**
   - Zona com lokey/hikey, root note, pitch keycenter.
   - Múltiplas zonas por instrumento.

2. **Velocity layers**
   - Múltiplos samples por zona, diferenciados por range de velocidade (lovel/hivel).
   - Crossfade opcional entre camadas.

3. **Round Robin**
   - Múltiplos samples alternados por mesma nota/velocidade.
   - Contador de ciclo por zona.

4. **Articulações**
   - Definição de articulações (sustain, staccato, pizzicato, etc.).
   - Key switching para mudança de articulação.

5. **Multitimbralidade**
   - Múltiplos instrumentos instanciados simultaneamente.
   - Cada um com seu próprio canal MIDI.

6. **Controle de polifonia**
   - Número máximo de vozes simultâneas configurável.
   - Estratégia de roubo de voz (oldest first, quietest first).

7. **Streaming de samples**
   - Leitura assíncrona do disco (thread separada da thread de áudio).
   - Buffer circular para samples longos.

8. **Envelopes ADSR básicos**
   - Ataque, decaimento, sustain, release por voz.

### Critérios de Aceitação
- [ ] Carregar instrumento com múltiplas zonas de teclado.
- [ ] Velocity layers funcionam (sample diferente para piano vs forte).
- [ ] Round Robin alternam samples em notas repetidas.
- [ ] Key switching troca articulação audível.
- [ ] Dois instrumentos tocam simultaneamente em canais MIDI diferentes.
- [ ] Streaming de sample longo (>30s) não trava a interface.
- [ ] Teste de processamento simultâneo: 10+ instrumentos, 128+ vozes, sem xruns.

---

## Fase 3 — Formatos

**Objetivo:** Suporte a SFZ, SF2, preparação para NKI/NKM/NCW, testes com bibliotecas legítimas.

### Entregas

1. **Parser SFZ**
   - Leitura de arquivo `.sfz` texto.
   - Opcodes: `sample`, `lokey`, `hikey`, `pitch_keycenter`, `lovel`, `hivel`, `volume`, `pan`.
   - `<group>` e `<region>`.
   - Resolução de caminhos de sample relativos ao arquivo SFZ.
   - Implementado via trait `InstrumentReader`.

2. **Parser SF2 (SoundFont 2.04)**
   - Leitura RIFF: chunks `INFO`, `sdta`, `pdta`.
   - Headers de preset, instrumento, sample.
   - Reprodução de samples embutidos no SF2.
   - Implementado via trait `InstrumentReader`.

3. **Preparação para NKI/NKM/NCW**
   - Estrutura em `nexus-kontakt-compat` com traits e stubs.
   - Definição dos campos a serem extraídos (product ID, nome, caminhos de samples, zonas).
   - **Não alegar suporte total** — declarar exatamente o que é extraído.

4. **Testes com bibliotecas legítimas**
   - Testar SFZ e SF2 de domínio público ou fornecidos pelo usuário.
   - Testar NKI apenas com arquivos não encriptados (quando disponíveis).
   - Instrumentos encriptados são detectados e pulados sem erro.

### Critérios de Aceitação
- [ ] Arquivo SFZ carrega e toca samples corretamente.
- [ ] Arquivo SF2 carrega presets e samples.
- [ ] Estrutura NKI/NKM/NCW preparada para futura implementação.
- [ ] Testes automatizados de carregamento e reprodução para cada formato.

---

## Fase 4 — Library Manager

**Objetivo:** Sistema completo de gerenciamento de bibliotecas com persistência e gerenciamento de memória.

### Entregas

1. **Banco de dados SQLite**
   - Schema: bibliotecas, instrumentos, samples, favoritos, coleções, configurações, uso de memória.
   - Migrações versionadas.
   - Feature `bundled` do `rusqlite`.

2. **Indexação**
   - Scan de pastas de biblioteca (qualquer unidade, incluindo externas).
   - Detecção automática de instrumentos (.nki, .sfz, .sf2, .wav, etc.).
   - Indexação incremental (não duplicar conteúdo já indexado).
   - Detecção de bibliotecas removidas/movidas (verificação de caminho).

3. **Organização**
   - Por fabricante, categoria e instrumento.
   - Metadados do NICNT (nome da biblioteca, UPID, versão).

4. **Favoritos e coleções**
   - Marcar instrumentos como favoritos.
   - Criar coleções personalizadas.

5. **Pesquisa**
   - Busca por nome de instrumento, fabricante, categoria.

6. **Persistência e gerenciamento de memória**
   - Configurações salvas entre sessões.
   - Caminho do banco de dados configurável (não restrito a C:).
   - Orçamento de RAM por biblioteca/instrumento respeitado.

### Critérios de Aceitação
- [ ] Adicionar biblioteca de qualquer unidade (HDD/SSD/externa).
- [ ] Indexar instrumentos automaticamente.
- [ ] Buscar instrumento por nome.
- [ ] Favoritar e criar coleções.
- [ ] Configurações persistem após reiniciar.
- [ ] Detectar biblioteca removida (caminho inválido).
- [ ] Teste de consumo de memória: índice cresce linearmente, não ilimitado.

---

## Fase 5 — Recursos Profissionais

**Objetivo:** Efeitos, mixer, modulação e automação.

### Entregas

1. **Cadeia de efeitos**
   - EQ paramétrico (3 bandas, ajustável).
   - Compressor (threshold, ratio, attack, release).
   - Limiter (prevenção de clipping na saída).
   - Reverb (convolução ou algoritmo simples).
   - Delay, Chorus, Flanger, Phaser.
   - Distortion, Saturation, Filter.

2. **Mixer**
   - Canais por instrumento e por saída.
   - Faders, pan, solo, mute.
   - Medidores de nível (peak/RMS).

3. **Roteamento**
   - Roteamento por instrumento, grupo e saída.
   - Múltiplas saídas de áudio.

4. **Modulação**
   - LFO (forma de onda, taxa, profundidade).
   - Matriz de modulação (origem → destino → quantidade).
   - Modulação por MIDI CC.

5. **Automação de parâmetros**
   - Expor parâmetros para automação DAW (no plugin).
   - Salvar/restaurar estado de automação.

### Critérios de Aceitação
- [ ] Cadeia de efeitos aplicável por instrumento.
- [ ] Mixer com pelo menos 8 canais e medidores.
- [ ] LFO modulando parâmetro audível.
- [ ] Automação de parâmetro funciona (plugin).

---

## Fase 6 — Integração DAW

**Objetivo:** Plugin VST3 para uso no Ableton Live e outros DAWs.

### Entregas

1. **Plugin VST3 (NIH-plug)**
   - Export VST3 via `nih_export_vst3!`.
   - Interface com `nih_plug_egui`.
   - Suporte a automação de parâmetros (sample-accurate se viável).

2. **MIDI e automação**
   - Receber MIDI do DAW.
   - Expor parâmetros para automação.

3. **Múltiplas saídas**
   - Suporte a múltiplos buses de saída no VST3.

4. **Teste no Ableton Live**
   - Carregar plugin, tocar notas, automação de parâmetros.

### Critérios de Aceitação
- [ ] Plugin VST3 carrega no Ableton Live.
- [ ] MIDI do DAW dispara notas no sampler.
- [ ] Automação de parâmetro gravada e reproduzida no DAW.
- [ ] Múltiplas saídas funcionam.

---

## Fase 7 — Otimização

**Objetivo:** Garantir desempenho na configuração de referência (Ryzen 5 5500, 24 GB RAM).

### Entregas

1. **Profiling**
   - Identificar gargalos de CPU e memória.
   - Ferramentas: `perf`, `valgrind`, `cargo-flamegraph`.

2. **Testes de estresse**
   - Múltiplos instrumentos simultâneos (20+).
   - Polifonia alta (128+ vozes).
   - Bibliotecas grandes (milhares de samples).

3. **Redução de latência**
   - Buffer de áudio ajustável (64-1024 samples).
   - Otimização de caminhos críticos da thread de áudio.

4. **Testes de estabilidade**
   - Teste de longo prazo (horas de reprodução contínua).
   - Teste de carregamento/descarga de instrumentos.

5. **Testes de memória e simultaneidade**
   - Detecção de vazamento de memória (valgrind/address sanitizer).
   - Crescimento de memória com o tempo (deve se estabilizar).
   - Processamento simultâneo de múltiplos instrumentos sem degradação.

6. **Compatibilidade com bibliotecas complexas**
   - Testar com bibliotecas orquestrais e cinemáticas reais.

### Critérios de Aceitação
- [ ] CPU < 20% com 10 instrumentos simultâneos na configuração de referência.
- [ ] Latência < 10 ms a 48 kHz, buffer 128.
- [ ] Nenhum travamento em teste de 4 horas.
- [ ] Memória estável (não há vazamento crescendo com o tempo).
- [ ] Nenhum xrun em teste de simultaneidade com 128+ vozes.

---

## Fase 8 — Migração da Interface (Standalone + VST3)

**Objetivo:** Substituir progressivamente a interface egui por uma única interface compartilhada baseada em Tauri 2 + Svelte 5 + TypeScript + Tailwind CSS, rodando no Standalone (Tauri) e no VST3 (WebView2 hospedado no editor nativo), sem regressões de áudio nem de funcionalidades.

**Pré-requisito obrigatório:** validar a POC de hospedagem WebView2 no editor VST3 (frontend Svelte funcionando, comunicação bidirecional, parâmetros reais, redimensionamento, fechamento/reabertura do editor). Somente após essa validação a arquitetura é considerada tecnicamente aprovada.

### Entregas

1. **POC de hospedagem WebView2 no VST3 (concluída — código em `crates/nexus-poc-webview2` e `crates/nexus-vst3-plugin/src/webview2_host.rs`)**
   - WebView2 compilado e integrado ao `nexus-vst3-plugin` sem remover o editor egui existente.
   - Comunicação bidirecional Rust ↔ frontend via `post_web_message_as_json` / `on_web_message_received`.
   - `cargo check --workspace` passa com 0 erros.
   - Execução renderizada requer WebView2 Runtime instalado no Windows (não disponível na máquina de validação atual).

2. **Contrato de comunicação (`docs/communication-contract.md`)**
   - Comandos discretos via IPC (JSON tipado).
   - Parâmetros de áudio em tempo real via `AtomicF32`/estruturas compartilhadas lock-free (zero IPC na thread de áudio).
   - Eventos MIDI via canal SPSC lock-free.
   - Telemetria via ring buffer binário.
   - Interface de serviços compartilhada (`AudioService`, `MidiService`, `InstrumentService`, `LibraryService`, `PresetService`, `SettingsService`, `TelemetryService`) com adaptadores `StandaloneTauriAdapter` e `VST3WebView2Adapter`.

3. **Preservação do existente**
   - Interface egui do Standalone e editor egui do VST3 mantidos como fallback.
   - Engine de áudio, 16 crates, LibraryManager, CoverStore, CoverCache, CoverDownloader, InstrumentLoaderService, sistema MIDI, configurações, persistência, decodificadores e compatibilidade de formatos preservados integralmente.
   - Nenhuma funcionalidade reimplementada antes de verificar reutilização via camada de serviços.

4. **Reconstrução incremental (após validação da POC)**
   - Design system → Layout principal e Sidebar → Library e capas → Browser multiformato → Play → Instrument Panel → Teclado MIDI → Knobs e sliders → Waveforms e meters → Settings → Integração completa Standalone/VST3.
   - Cada etapa compilada, executada e validada antes de avançar.

### Critérios de Aceitação
- [ ] POC WebView2 no VST3 validada (frontend Svelte rodando, comunicação funcionando).
- [ ] `cargo check --workspace` e `cargo test --workspace` passam.
- [ ] Nenhuma regressão de áudio (testes existentes do engine continuam verdes).
- [ ] Formatos existentes continuam funcionando (SFZ, SF2, WAV, AIFF, FLAC, Kontakt, Decent Sampler, EastWest).
- [ ] Bibliotecas, capas, favoritos, recents e persistência preservados.
- [ ] MIDI funcionando corretamente.
- [ ] Documentação da arquitetura e do contrato de comunicação atualizada.
- [ ] Fallback egui mantido até validação completa da nova UI.

---

## Riscos e Mitigações

| Risco | Probabilidade | Impacto | Mitigação |
|-------|--------------|---------|-----------|
| NKI não totalmente documentado | Alta | Alto | Declarar limitações; implementar progressivamente; não alegar suporte total |
| DRM encriptado impede leitura de NKI comerciais | Alta | Médio | Detectar e pular gracefulmente; focar em formatos abertos (SFZ, SF2, WAV) |
| Latência de áudio inadequada | Média | Alto | Profiling contínuo; buffer ajustável; CPAL com backend ASIO no Windows |
| Consumo de memória elevado com bibliotecas grandes | Média | Médio | Streaming desde o início; pré-carregamento configurável; cache LRU; descarga de instrumentos não usados |
| Nenhum arquivo de teste NKI disponível | Média | Médio | Criar NKI de teste simples ou usar formatos abertos para validação inicial |
| Symphonia não suportar algum formato específico | Média | Médio | hound como fallback para WAV; avaliar outros decoders se necessário |

---

## Próximo Passo Imediato

Apresentar esta arquitetura revisada + matriz de compatibilidade + plano de implementação ao usuário para **aprovação explícita** antes de iniciar qualquer implementação de código da Fase 1.
