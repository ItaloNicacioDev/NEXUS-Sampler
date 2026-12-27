# NEXUS Sampler — Matriz de Compatibilidade de Formatos

**Versão:** 0.2 (revisada após ajustes técnicos)  
**Data:** 27/12/2026  
**Status:** Planejamento (baseado em pesquisa técnica, sem implementação ainda)

---

## Legenda

| Status | Significado |
|--------|-------------|
| ✅ Suportado | Implementado e testado com arquivos reais |
| ⚠️ Parcial | Parte das funcionalidades funciona, limitações documentadas |
| 🔍 Investigação | Estrutura parcialmente conhecida, requer reverse engineering |
| ❌ Não suportado | Não implementado, sem previsão ou sem viabilidade legal/técnica |
| 🔮 Futuro | Estrutura planejada para ser suportada, mas ainda não iniciada |

---

## Formatos de Áudio (Samples)

| Formato | Extensão | Status | Detalhes | Limitações conhecidas |
|---------|----------|--------|----------|----------------------|
| WAV (PCM) | `.wav` | ❌ (planejado, Fase 1) | Symphonia + hound (fallback). RIFF, bem documentado. | None |
| AIFF | `.aiff`, `.aif` | ❌ (planejado, Fase 1) | Symphonia. RIFF-based, bem documentado. | None |
| FLAC | `.flac` | ❌ (planejado, Fase 1) | Symphonia. Codec lossless aberto. | Depende do suporte do Symphonia à versão |
| NCW (NI Compressed Wave) | `.ncw` | 🔮 Futuro | Lossless proprietário da NI. Crate `ncw` existe (comunidade). | Não é especificação oficial da NI; requer testes com arquivos reais |

---

## Formatos de Instrumento

| Formato | Extensão | Status | Detalhes | Limitações conhecidas |
|---------|----------|--------|----------|----------------------|
| SFZ | `.sfz` | ❌ (planejado, Fase 3) | Texto legível, especificação em sfzformat.com. Trait `InstrumentReader` padronizado. | Opcões avançados (curvas, controles) podem exigir implementação faseada |
| SF2 (SoundFont 2.04) | `.sf2` | ❌ (planejado, Fase 3) | Especificação oficial disponível, RIFF-based. Trait `InstrumentReader`. | Versões muito antigas (SF1) não planejadas |
| NKI (Kontakt Instrument) | `.nki` | 🔮 Futuro | Container NI proprietário (chunks DSIN, AUTHORING_APP, SOUNDINFO). Documentação parcial via comunidade/File Atlas. Não é especificação oficial da NI. | Zonas, grupos e samples referenciados parcialmente decodáveis. Scripts KSP não suportados. Instrumentos encriptados/DRM são pulados. |
| NKM (Kontakt Multi) | `.nkm` | 🔮 Futuro | Mesmo container NI do NKI, com sub-containers DSINu. Reaproveita parsing do NKI. | Parsing de sub-instrumentos dentro do multi é deferido. |
| NKC | `.nkc` | ❌ | Não documentado publicamente | Não planejado |
| NKP | `.nkp` | ❌ | Não documentado publicamente | Não planejado |
| NICNT | `.nicnt` | ❌ (planejado, Fase 4) | Header binário + XML ProductHints, documentado via File Atlas | Apenas leitura de metadados de biblioteca (nome, UPID, versão) |

---

## Recursos de Sampler (independentemente do formato)

| Recurso | Status | Fase | Detalhes |
|---------|--------|------|----------|
| Reprodução de samples (WAV via Symphonia/hound) | ❌ Planejado | 1 | Interpolação linear/cúbica |
| Múltiplas taxas de amostragem | ❌ Planejado | 1 | Resampling via fundsp/dasp |
| Streaming de samples (disco sob demanda) | ❌ Planejado | 1 | Arquitetura desde o início, buffer circular |
| Cache e pré-carregamento configurável | ❌ Planejado | 1 | LRU, orçamento de RAM por instrumento |
| Velocity layers | ❌ Planejado | 2 | Mapeamento por range de velocidade |
| Round Robin | ❌ Planejado | 2 | Ciclagem entre samples alternados |
| Key Switching | ❌ Planejado | 2 | Notas de gatilho para articulações |
| Zonas de teclado | ❌ Planejado | 2 | Lokey/hikey por zona |
| Envelopes ADSR | ❌ Planejado | 2/5 | Ataque, decaimento, sustain, release |
| Modulação LFO | ❌ Planejado | 5 | LFO para pitch/filtro/volume |
| MIDI CC | ❌ Planejado | 2/5 | Controle por controladores MIDI |
| Pitch Bend | ❌ Planejado | 2 | Desvio de tom |
| Sustain (CC 64) | ❌ Planejado | 2 | Pedal de sustain |
| Aftertouch | ❌ Planejado | 5 | Pressão após o toque |
| Legato | ❌ Planejado | 2 | Transição entre notas |
| Portamento | ❌ Planejado | 2 | Deslizamento entre notas |
| Multitimbralidade | ❌ Planejado | 2 | Múltiplos instrumentos simultâneos |
| Controle de polifonia | ❌ Planejado | 2 | Limite de vozes simultâneas |
| Múltiplas saídas | ❌ Planejado | 6 | Roteamento por instrumento/saída |
| Automação de parâmetros | ❌ Planejado | 5 | Automação DAW |
| Efeitos (EQ, compressor, reverb, etc.) | ❌ Planejado | 5 | Cadeia de efeitos integrada |

---

## Compatibilidade Kontakt — Detalhes Técnicos

### O que é possível ler do NKI (via NI Container, documentado pela comunidade)

| Elemento | Localização | Status de conhecimento |
|----------|-------------|----------------------|
| Product ID da biblioteca | Chunk `AUTHORING_APP` | ✅ Conhecido |
| Nome do instrumento | Chunk `SOUNDINFO` | ✅ Conhecido |
| Autor/Vendor | Chunk `SOUNDINFO` | ✅ Conhecido |
| Categoria/subcategoria | Chunk `SOUNDINFO` | ✅ Conhecido |
| Caminhos de samples | Dados descomprimidos do preset | ✅ Conhecido (formato de segmentos) |
| Preview NKS (`.ogg`) | Convenção de nomeação `.previews/` | ✅ Conhecido |

### O que NÃO é oficialmente documentado pela NI

| Elemento | Status | Implicação |
|----------|--------|------------|
| Estrutura completa de zonas e grupos dentro do preset | ❌ Não documentado | Requer reverse engineering progressivo |
| Scripts KSP (Kontakt Script Processor) | ❌ Não documentado | Não suportado — limita articulações complexas |
| Formato de encriptação/DRM | ❌ Não documentado | Instrumentos encriptados são pulados |
| NCW algoritmo exato de compressão | ⚠️ Parcial (comunidade) | Crate `ncw` existe mas não é oficial |

### Política de DRM e Licenciamento

- Instrumentos Kontakt encriptados/protegidos por DRM: **detectados e pulados gracefulmente**.
- Nenhuma tentativa de quebra de licença, autenticação ou proteção de conteúdo.
- Nenhum código proprietário da NI utilizado.
- Interoperabilidade independente apenas quando tecnicamente e legalmente possível.

---

## Plano de Validação

Antes de marcar qualquer formato como "✅ Suportado", serão necessários:

1. Arquivos de teste reais (fornecidos pelo usuário ou criados internamente).
2. Testes automatizados de carregamento e reprodução (incluindo testes de áudio off-line).
3. Documentação de limitações conhecidas.
4. Aprovação do usuário.
