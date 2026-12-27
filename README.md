# NEXUS Sampler

Universal Professional Instrument Engine — um sampler profissional de instrumentos virtuais, desenvolvido em Rust, com foco em compatibilidade progressiva com bibliotecas Kontakt e ecossistemas de instrumentos virtuais (SFZ, SF2, WAV, AIFF, FLAC).

## Status

🚧 **Em planejamento** — Fase 0 (pesquisa e arquitetura) concluída. Arquitetura revisada conforme ajustes técnicos. Aguardando **aprovação explícita** para iniciar a implementação da Fase 1.

## Documentos

- `docs/architecture.md` — Arquitetura técnica detalhada (versão 0.2 revisada)
- `docs/compatibility-matrix.md` — Matriz de compatibilidade de formatos (versão 0.2 revisada)
- `docs/implementation-plan.md` — Plano de implementação por fases (versão 0.2 revisada)

## Ajustes Técnicos Aplicados (v0.2)

1. **Separação completa do Audio Engine:** `nexus-audio-engine` é agnóstico de backend; CPAL usado apenas pelo standalone, NIH-plug apenas pelo VST3/CLAP. Ambos usam o mesmo motor.
2. **Symphonia avaliado:** decoder principal para WAV, AIFF, FLAC; hound como fallback WAV PCM.
3. **Crates consolidados:** de 17 para 12 crates, evitando fragmentação excessiva.
4. **Streaming desde o início:** cache LRU, pré-carregamento, gerenciamento de memória por instrumento, buffer circular — planejados na Fase 1.
5. **NKI/NKM/NCW preservados:** `nexus-kontakt-compat` preparado para futura implementação; motor não limitado a WAV/SFZ.
6. **Traits padronizados:** `SampleReader` e `InstrumentReader` em `nexus-core` permitem adicionar formatos independentemente.
7. **Thread de áudio segura:** zero alocações, zero I/O de disco, zero locks na thread de processamento em tempo real.
8. **Testes abrangentes:** unitários, áudio (off-line), estabilidade, memória, processamento simultâneo.
9. **Preservação:** todos os arquivos e decisões anteriores mantidos; nenhuma alteração fora do projeto.

## Stack Tecnológica

| Camada | Tecnologia |
|--------|-----------|
| Linguagem | Rust |
| Áudio (standalone) | CPAL |
| Plugin VST3/CLAP | NIH-plug |
| Interface (desktop) | egui |
| Interface (plugin) | nih_plug_egui |
| DSP | fundsp + dasp |
| Decodificação de áudio | Symphonia (principal) + hound (fallback WAV) |
| Banco de dados | rusqlite (SQLite, bundled) |
| Formato Kontakt | Parsing binário custom (NI Container) — futuro |
| NCW | ncw crate (comunidade) — futuro |

## Módulos (Cargo Workspace — 12 crates)

- `nexus-core` — Tipos compartilhados, traits padronizados (`SampleReader`, `InstrumentReader`), erros
- `nexus-audio-engine` — Motor de áudio puro, agnóstico de backend
- `nexus-sample-engine` — Vozes, streaming, cache LRU, gerenciamento de memória
- `nexus-format-readers` — Parsers WAV, SFZ, SF2, etc. via traits padronizados
- `nexus-kontakt-compat` — NI Container (NKI/NKM), NCW, NICNT (preparado para futuro)
- `nexus-library-manager` — Indexação SQLite, scan de pastas, biblioteca
- `nexus-midi-engine` — Entrada MIDI, CC, pitch bend, key switches
- `nexus-dsp-engine` — Filtros, envelopes ADSR, LFOs, interpolação
- `nexus-effects-engine` — EQ, compressor, reverb, delay, etc.
- `nexus-routing-engine` — Roteamento de áudio por instrumento/saída
- `nexus-desktop-app` — Aplicativo desktop (egui) + backend CPAL
- `nexus-vst3-plugin` — Plugin VST3/CLAP (NIH-plug) + interface egui
- `nexus-settings` — Persistência de configurações
- `nexus-diagnostics` — Profiling, health checks, testes de estabilidade

## Regras Obrigatórias de Engenharia

1. Não criar interfaces falsas ou funcionalidades apenas visuais.
2. Não declarar suporte a formatos sem testes reais.
3. Não substituir funcionalidades complexas por implementações simplificadas sem documentar limitações.
4. Não comprometer a estabilidade do motor de áudio.
5. Criar testes automatizados para componentes principais (incluindo áudio, estabilidade, memória e simultaneidade).
6. Documentar formatos suportados e limitações.
7. Manter o projeto modular, sem fragmentação excessiva.
8. Não baixar bibliotecas comerciais automaticamente.
9. Não implementar mecanismos de quebra de licenciamento.
10. Priorizar código legível, manutenção e desempenho.
11. Thread de áudio livre de bloqueios: zero alocações, zero I/O de disco, zero locks.
12. Motor de áudio agnóstico de backend.
13. Streaming desde o início: cache, pré-carregamento e gerenciamento de memória.
14. Interface padronizada para leitores de formatos.

## Memória do Projeto

Os arquivos de contexto, tarefas e próximos passos estão em:
`D:\OpenCode\memory\projects\F-BACKUP-FREELA-PROGRAMS-SOFTWARES-Open-Source-NEXUS-Sampler\`
