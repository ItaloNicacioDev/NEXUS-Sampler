<script lang="ts">
  // Notas musicais (MIDI) — C0 = 12, C4 (dó central) = 60.
  const WHITE_PITCHES = [0, 2, 4, 5, 7, 9, 11]; // C D E F G A B
  const BLACK_PITCHES = [1, 3, 6, 8, 10]; // C# D# F# G# A#
  const PITCH_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

  interface Props {
    /** Primeira nota MIDI (padrão C2 = 36). */
    from?: number;
    /** Última nota MIDI (padrão C6 = 72). */
    to?: number;
    /** Largura de cada tecla branca em px. */
    whiteKeyWidth?: number;
    /** Altura total do teclado em px. */
    height?: number;
    /** Velocidade atual 0-127 aplicada nas notas pressionadas. */
    velocity?: number;
    /** Cor por nota (ex.: cores de articulação/keyswitch). */
    noteColors?: Record<number, string>;
    disabled?: boolean;
    onNoteOn?: (note: number, velocity: number) => void;
    onNoteOff?: (note: number) => void;
    /** Rótulo acessível para o teclado. */
    ariaLabel?: string;
  }

  let {
    from = 36,
    to = 72,
    whiteKeyWidth = 22,
    height = 130,
    velocity = 100,
    noteColors = {},
    disabled = false,
    onNoteOn,
    onNoteOff,
    ariaLabel = 'Teclado MIDI',
  }: Props = $props();

  const blackKeyWidth = whiteKeyWidth * 0.6;
  const blackKeyHeight = height * 0.55;

  // ------------------------------------------------------------------
  // Lista de notas brancas no intervalo, com posição entre as brancas
  // ------------------------------------------------------------------

  type WhiteKey = { note: number; pitch: number; octave: number; index: number; left: number };

  let whiteKeys = $derived.by(() => {
    const keys: WhiteKey[] = [];
    let index = 0;
    for (let note = from; note <= to; note++) {
      const pitch = note % 12;
      if (!WHITE_PITCHES.includes(pitch)) continue;
      const octave = Math.floor(note / 12) - (pitch < 3 ? 1 : 0); // ajuste C=início da oitava
      keys.push({ note, pitch, octave, index, left: index * whiteKeyWidth });
      index++;
    }
    return keys;
  });

  let blackKeyPositions = $derived.by(() => {
    const positions: { note: number; left: number }[] = [];
    const whiteByPitch = new Map<number, number>();
    whiteKeys.forEach((k) => whiteByPitch.set(k.pitch, k.left));
    const pitchToNote = (pitch: number) => {
      const found = whiteKeys.find((k) => k.pitch === pitch);
      return found ? found.note : null;
    };
    BLACK_PITCHES.forEach((pitch) => {
      // Sustenido fica entre a nota branca de pitch e a próxima branca acima.
      const below = [0, 2, 5, 7, 9].includes(pitch) ? pitch : null;
    });
    // Simples e robusto: posição relativa à tecla branca imediatamente abaixo.
    BLACK_PITCHES.forEach((pitch) => {
      const basePitches: Record<number, number> = { 1: 0, 3: 2, 6: 5, 8: 7, 10: 9 };
      const base = basePitches[pitch];
      const baseNote = pitchToNote(base);
      if (baseNote === null) return;
      const baseKey = whiteKeys.find((k) => k.note === baseNote);
      if (!baseKey) return;
      const note = baseNote + 1;
      positions.push({ note, left: baseKey.left + whiteKeyWidth * 0.60 });
    });
    return positions;
  });

  // ------------------------------------------------------------------
  // Estado de pressionadas
  // ------------------------------------------------------------------

  let pressed = new Set<number>();
  let activeKeys = $derived.by(() => [...pressed].sort((a, b) => a - b));

  function noteName(note: number): string {
    return PITCH_NAMES[note % 12] + (Math.floor(note / 12) - 1);
  }

  function octaveOf(note: number): number {
    return Math.floor(note / 12) - 1;
  }

  function isWhite(note: number): boolean {
    return WHITE_PITCHES.includes(note % 12);
  }

  function press(note: number): void {
    if (disabled || pressed.has(note)) return;
    pressed.add(note);
    onNoteOn?.(note, velocity);
  }

  function release(note: number): void {
    if (!pressed.has(note)) return;
    pressed.delete(note);
    onNoteOff?.(note);
  }

  function releaseAll(): void {
    activeKeys.forEach((note) => release(note));
  }

  function onKeyMouseDown(e: MouseEvent, note: number): void {
    e.preventDefault();
    press(note);
  }

  function onKeyMouseUp(e: MouseEvent, note: number): void {
    release(note);
  }

  function onKeyKeyDown(e: KeyboardEvent, note: number): void {
    if (disabled) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      press(note);
    }
  }

  function onKeyKeyUp(e: KeyboardEvent, note: number): void {
    if (e.key === 'Enter' || e.key === ' ') release(note);
  }

  // Garante que soltas sejam notificadas mesmo soltando o mouse fora do teclado.
  let globalListenersBound = $state(false);

  $effect(() => {
    if (!globalListenersBound) {
      window.addEventListener('mouseup', releaseAll);
      window.addEventListener('touchend', releaseAll);
      window.addEventListener('touchcancel', releaseAll);
      globalListenersBound = true;
    }
  });
</script>

<div
  class="midi-keyboard"
  style="--w: {whiteKeyWidth}px; --h: {height}px"
  role="grid"
  aria-label={ariaLabel}
>
  <!-- Camada das teclas pretas (por cima das brancas) -->
  <div class="black-keys" style="height: {height}px">
    {#each blackKeyPositions as bk}
      <div
        class="key black"
        style="left: {bk.left}px; width: {blackKeyWidth}px"
        data-note={bk.note}
        aria-label={noteName(bk.note)}
        tabindex={disabled ? undefined : 0}
        class:pressed={pressed.has(bk.note)}
        style:background-color={noteColors[bk.note]}
        onmousedown={(e) => onKeyMouseDown(e, bk.note)}
        onmouseup={(e) => onKeyMouseUp(e, bk.note)}
        onkeydown={(e) => onKeyKeyDown(e, bk.note)}
        onkeyup={(e) => onKeyKeyUp(e, bk.note)}
        ontouchstart={(e) => {
          e.preventDefault();
          press(bk.note);
        }}
        ontouchend={() => release(bk.note)}
      >
        <div class="key-name">{noteName(bk.note).replace('#', '♯')}</div>
      </div>
    {/each}
  </div>

  <!-- Camada das teclas brancas -->
  <div class="white-keys" style="height: {height}px">
    {#each whiteKeys as wk}
      <div
        class="key white"
        style="left: {wk.left}px"
        data-note={wk.note}
        aria-label={noteName(wk.note)}
        tabindex={disabled ? undefined : 0}
        class:pressed={pressed.has(wk.note)}
        style:background-color={pressed.has(wk.note) ? (noteColors[wk.note] || '') : ''}
        onmousedown={(e) => onKeyMouseDown(e, wk.note)}
        onmouseup={(e) => onKeyMouseUp(e, wk.note)}
        onkeydown={(e) => onKeyKeyDown(e, wk.note)}
        onkeyup={(e) => onKeyKeyUp(e, wk.note)}
        ontouchstart={(e) => {
          e.preventDefault();
          press(wk.note);
        }}
        ontouchend={() => release(wk.note)}
      >
        <div class="key-name">{noteName(wk.note).replace('#', '♯')}</div>
        {#if wk.pitch === 0}
          <div class="key-octave">{wk.octave}</div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .midi-keyboard {
    position: relative;
    display: flex;
    align-items: flex-end;
    height: var(--h, 130px);
    width: 100%;
    overflow-x: auto;
    overflow-y: hidden;
    background: rgb(var(--color-nexus-bg));
  }

  .white-keys {
    position: relative;
    display: flex;
    height: 100%;
  }

  .black-keys {
    position: absolute;
    inset: 0;
    display: flex;
    pointer-events: none;
  }

  .black-keys .key {
    pointer-events: auto;
  }

  .key {
    position: absolute;
    top: 0;
    bottom: 0;
    border: 1px solid rgb(var(--color-nexus-border));
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    font-size: 10px;
    transition: background-color 60ms ease, z-index 0s;
    z-index: 1;
  }

  .key.white {
    width: var(--w, 22px);
    background: rgb(var(--color-nexus-text));
    color: rgb(var(--color-nexus-bg));
  }

  .key.white:not(.pressed) {
    border-color: rgb(var(--color-nexus-border));
  }

  .key.white.pressed {
    background: rgb(var(--color-nexus-accent));
    border-color: rgb(var(--color-nexus-accent));
    z-index: 2;
    color: rgb(var(--color-nexus-bg));
  }

  .key.white.pressed[style*='background-color'] {
    background: rgb(var(--color-nexus-surface-active));
  }

  .key.black {
    width: calc(var(--w, 22px) * 0.6);
    height: calc(var(--h, 130px) * 0.55);
    bottom: calc(var(--h, 130px) * 0.45);
    background: rgb(var(--color-nexus-bg));
    color: rgb(var(--color-nexus-text));
    border-bottom: none;
    border-top-left-radius: 3px;
    border-top-right-radius: 3px;
    z-index: 3;
  }

  .key.black.pressed {
    background: rgb(var(--color-nexus-accent));
    z-index: 4;
  }

  .key.black.pressed[style*='background-color'] {
    background: rgb(var(--color-nexus-surface-active));
  }

  .key-name {
    margin-bottom: 6px;
    opacity: 0.55;
    font-variant-numeric: tabular-nums;
  }

  .key.pressed .key-name {
    opacity: 0.9;
  }

  .key-octave {
    margin-bottom: 2px;
    font-size: 9px;
    opacity: 0.45;
  }

  /* Barra lateral com nome da nota ao clicar (feedback) */
  .key.pressed::after {
    content: '';
    position: absolute;
    top: 6px;
    left: 50%;
    transform: translateX(-50%);
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.6;
  }

  .key:focus-visible {
    outline: 2px solid rgb(var(--color-nexus-accent));
    outline-offset: 2px;
  }

  .midi-keyboard::-webkit-scrollbar {
    height: 6px;
  }
  .midi-keyboard::-webkit-scrollbar-thumb {
    background: rgb(var(--color-nexus-border));
    border-radius: 3px;
  }
</style>
