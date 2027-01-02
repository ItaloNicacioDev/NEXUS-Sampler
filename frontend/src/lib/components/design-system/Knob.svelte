<script lang="ts">
  interface KnobChange {
    value: number;
    formatted: string;
  }

  interface Props {
    /** Valor normalizado de 0 a 1. */
    value?: number;
    /** Passo de incremento (em unidades reais). */
    step?: number;
    /** Valor mínimo real. */
    min?: number;
    /** Valor máximo real. */
    max?: number;
    /** Nome curto do parâmetro (ex.: Volume, Pan). */
    name?: string;
    /** Rótulo estendido exibido abaixo do valor. */
    label?: string;
    /** Unidade de exibição (ex.: dB, ms, semitons). */
    unit?: string;
    /** Formatar o valor exibido. Recebe o valor real e retorna string. */
    format?: (value: number) => string;
    disabled?: boolean;
    size?: number;
    /** Callback ao alterar o valor (retorna valor real normalizado 0-1 e formatado). */
    onChange?: (change: KnobChange) => void;
  }

  let {
    value = 0,
    step = 0.01,
    min = 0,
    max = 1,
    name = '',
    label = '',
    unit = '',
    format,
    disabled = false,
    size = 96,
    onChange,
  }: Props = $props();

  // ------------------------------------------------------------------
  // Estado
  // ------------------------------------------------------------------

  let dragging = $state(false);
  let hover = $state(false);

  /** Valor real (min..max) derivado do normalizado. */
  let realValue = $derived.by(() => min + value * (max - min));

  /** Valor exibido. */
  let displayValue = $derived.by(() => {
    if (format) return format(realValue);
    if (Number.isInteger(realValue)) return `${realValue}${unit}`;
    return `${realValue.toFixed(2)}${unit}`;
  });

  const radius = size / 2;
  const trackInner = radius * 0.62;
  const degToRad = Math.PI / 180;

  // Ângulo do ponteiro em graus, 0 = topo, aumento no sentido horário:
  // -135 (baixo-esquerda) .. 0 (topo) .. +135 (baixo-direita) — curso de 270°.
  let pointerAngle = $derived.by(() => -135 + value * 270);

  /** Sweep do arco de progresso em graus. */
  let arcSweep = $derived.by(() => Math.max(0, value * 270));
  let largeArc = $derived.by(() => (arcSweep > 180 ? 1 : 0));

  // Pontos do arco de progresso (coordenadas de tela: y para baixo).
  let arcStartX = $derived.by(() => radius + trackInner * Math.sin(-135 * degToRad));
  let arcStartY = $derived.by(() => radius - trackInner * Math.cos(-135 * degToRad));
  let arcEndX = $derived.by(() => radius + trackInner * Math.sin(pointerAngle * degToRad));
  let arcEndY = $derived.by(() => radius - trackInner * Math.cos(pointerAngle * degToRad));

  function formatAngle(deg: number): string {
    return `${Math.round(deg * 100) / 100}`;
  }

  // ------------------------------------------------------------------
  // Interação (arrasto vertical, como knobs de hardware)
  // ------------------------------------------------------------------

  let startY = 0;
  let startValue = 0;

  function startDrag(clientY: number): void {
    if (disabled) return;
    dragging = true;
    startY = clientY;
    startValue = value;
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }

  function onMove(e: MouseEvent): void {
    const dy = e.clientY - startY;
    // Sensibilidade: pixels => fração do intervalo
    const delta = (-dy / size) * 0.5;
    setValue(startValue + delta);
  }

  function onUp(): void {
    dragging = false;
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
  }

  function onWheel(e: WheelEvent): void {
    if (disabled) return;
    e.preventDefault();
    const delta = (-e.deltaY / 100) * 0.02;
    setValue(value + delta);
  }

  function setValue(next: number): void {
    const clamped = Math.min(1, Math.max(0, next));
    if (clamped === value) return;
    // Não reatribui value (prop externo); notifica o dono do estado.
    if (onChange) {
      const real = min + clamped * (max - min);
      const snapped = Math.round(real / step) * step;
      const normalized = (snapped - min) / (max - min);
      onChange({ value: normalized, formatted: displayValueAt(snapped) });
    }
  }

  function displayValueAt(real: number): string {
    if (format) return format(real);
    if (Number.isInteger(real)) return `${real}${unit}`;
    return `${real.toFixed(2)}${unit}`;
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (disabled) return;
    const stepNorm = step / (max - min);
    let next = value;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') next += stepNorm;
    if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') next -= stepNorm;
    if (e.key === 'Home') next = 0;
    if (e.key === 'End') next = 1;
    if (next !== value) {
      e.preventDefault();
      setValue(next);
    }
  }
</script>

<div
  class="nexus-knob"
  class:knob-dragging={dragging}
  class:knob-hover={hover}
  class:knob-disabled={disabled}
  onmouseenter={() => (hover = true)}
  onmouseleave={() => (hover = false)}
  onmousedown={(e) => startDrag(e.clientY)}
  onwheel={onWheel}
  onkeydown={onKeyDown}
  tabindex={disabled ? undefined : 0}
  role="slider"
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={realValue}
  aria-label={label || name}
>
  <svg class="knob-svg" width={size} height={size} viewBox="0 0 {size} {size}">
    <!-- Caminho de fundo -->
    <path
      class="knob-track"
      d="M {radius} {radius} m {-{trackInner}} 0 a {trackInner} {trackInner} 0 1 1 {trackInner * 2} 0 a {trackInner} {trackInner} 0 1 1 -{trackInner * 2} 0"
    />
    <!-- Arco de progresso (curso de 270°, baixo-esquerda → topo → baixo-direita) -->
    <path
      class="knob-progress"
      d="M {arcStartX} {arcStartY}
         A {trackInner} {trackInner} 0 {largeArc} 1 {arcEndX} {arcEndY}"
    />
    <!-- Ponteiro -->
    <line
      class="knob-pointer"
      x1={radius}
      y1={radius}
      x2={radius + radius * 0.72 * Math.sin((pointerAngle * Math.PI) / 180)}
      y2={radius - radius * 0.72 * Math.cos((pointerAngle * Math.PI) / 180)}
    />
    <circle class="knob-center" cx={radius} cy={radius} r={radius * 0.09} />
  </svg>

  <div class="knob-body">
    {#if name}
      <div class="knob-name text-xs text-nexus-text-secondary">{name}</div>
    {/if}
    <div class="knob-value text-sm font-mono font-medium text-nexus-text">
      {displayValue}
    </div>
    {#if label}
      <div class="knob-label text-[10px] text-nexus-text-muted">{label}</div>
    {/if}
  </div>
</div>

<style>
  .nexus-knob {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
    user-select: none;
    outline: none;
  }

  .nexus-knob:focus-visible {
    outline: 2px solid var(--color-nexus-accent);
    outline-offset: 3px;
    border-radius: var(--radius-nexus-sm);
  }

  .nexus-knob.knob-disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .knob-svg {
    overflow: visible;
    touch-action: none;
  }

  .knob-track {
    fill: none;
    stroke: rgb(var(--color-nexus-border));
    stroke-width: 6;
    stroke-linecap: round;
  }

  .knob-progress {
    fill: none;
    stroke: rgb(var(--color-nexus-accent));
    stroke-width: 6;
    stroke-linecap: round;
    transition: stroke-dashoffset 120ms cubic-bezier(0.4, 0, 0.2, 1);
  }

  .knob-pointer {
    stroke: rgb(var(--color-nexus-accent));
    stroke-width: 4;
    stroke-linecap: round;
    pointer-events: none;
  }

  .knob-center {
    fill: rgb(var(--color-nexus-text-muted));
  }

  .knob-hover .knob-center {
    fill: rgb(var(--color-nexus-accent));
  }

  .knob-dragging .knob-center {
    fill: rgb(var(--color-nexus-accent-hover));
  }

  .knob-body {
    text-align: center;
    line-height: 1.2;
  }

  .knob-name {
    opacity: 0.7;
  }

  .knob-value {
    font-variant-numeric: tabular-nums;
  }

  .knob-label {
    opacity: 0.6;
  }
</style>
