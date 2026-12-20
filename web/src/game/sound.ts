// Short synthesized table sounds: no audio files, nothing to download. Off switch lives in localStorage.
// Volume and per-cue suppression inspired by RETORETO/UnderWorldPro GameSfx (ba21b586, d8183115).
const KEY = 'hegemony.sound';
const VOLUME = 'hegemony.volume';
let master: GainNode;
let context: AudioContext | null = null;
const last = new Map<string, number>();

export const soundOn = () => localStorage.getItem(KEY) !== 'off';
export const volume = () => Number(localStorage.getItem(VOLUME) ?? 100);
function adjust() {
  if (master) master.gain.value = soundOn() ? volume() / 100 : 0;
}
export function setSoundOn(on: boolean) {
  localStorage.setItem(KEY, on ? 'on' : 'off');
  adjust();
}
export function setVolume(percent: number) {
  localStorage.setItem(VOLUME, String(Math.min(100, Math.max(0, percent))));
  adjust();
}

function audio() {
  if (typeof AudioContext === 'undefined') return null;
  if (!context) {
    context = new AudioContext();
    master = context.createGain();
    master.connect(context.destination);
    adjust();
  }
  if (context.state === 'suspended') void context.resume();
  return context.state === 'running' ? context : null;
}

// One enveloped oscillator, optionally gliding to another pitch.
function tone(ctx: AudioContext, at: number, freq: number, length: number, type: OscillatorType, peak: number, glideTo?: number) {
  const osc = ctx.createOscillator(), gain = ctx.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, at);
  if (glideTo) osc.frequency.exponentialRampToValueAtTime(glideTo, at + length);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(peak, at + 0.012);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  osc.connect(gain).connect(master);
  osc.start(at);
  osc.stop(at + length + 0.02);
}

// A short band of noise, for paper and fire.
function hiss(ctx: AudioContext, at: number, length: number, peak: number, from: number, to: number) {
  const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * length), ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  const source = ctx.createBufferSource(), filter = ctx.createBiquadFilter(), gain = ctx.createGain();
  source.buffer = buffer;
  filter.type = 'bandpass';
  filter.frequency.setValueAtTime(from, at);
  filter.frequency.exponentialRampToValueAtTime(to, at + length);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(peak, at + 0.02);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  source.connect(filter).connect(gain).connect(master);
  source.start(at);
}

const cues = {
  lift: (ctx: AudioContext, t: number) => hiss(ctx, t, .15, .095, 600, 2500),
  // A card slapped onto the table.
  play: (ctx: AudioContext, t: number) => { hiss(ctx, t, 0.12, 0.25, 1800, 600); tone(ctx, t, 140, 0.14, 'sine', 0.18, 70); },
  // A card turned over.
  flip: (ctx: AudioContext, t: number) => { hiss(ctx, t, 0.09, 0.18, 900, 3200); tone(ctx, t + 0.05, 520, 0.12, 'triangle', 0.06, 780); },
  // A card burning away.
  burn: (ctx: AudioContext, t: number) => { hiss(ctx, t, 0.55, 0.22, 2400, 300); tone(ctx, t, 220, 0.5, 'sawtooth', 0.035, 55); },
  // A region taken: two bell partials.
  score: (ctx: AudioContext, t: number) => { tone(ctx, t, 660, 0.9, 'sine', 0.1); tone(ctx, t + 0.09, 990, 0.8, 'sine', 0.07); tone(ctx, t + 0.18, 1320, 0.7, 'sine', 0.04); },
  // Your action phase opens: a low soft chime.
  turn: (ctx: AudioContext, t: number) => { tone(ctx, t, 392, 0.5, 'triangle', 0.08); tone(ctx, t + 0.12, 587, 0.6, 'triangle', 0.06); },
};

export type Cue = keyof typeof cues;

function voice(name: string) {
  if (!soundOn() || !volume()) return;
  const now = performance.now();
  if (now - (last.get(name) ?? -Infinity) < 80) return;
  const ctx = audio();
  if (ctx) last.set(name, now);
  return ctx;
}

export function cue(name: Cue) {
  const ctx = voice(name);
  if (ctx) cues[name](ctx, ctx.currentTime + 0.01);
}

// Browsers only start audio after a gesture; the first click or key on the page unlocks it.
export function unlockSound() {
  const stop = () => { window.removeEventListener('pointerdown', wake); window.removeEventListener('keydown', wake); };
  const wake = () => { audio(); stop(); };
  window.addEventListener('pointerdown', wake);
  window.addEventListener('keydown', wake);
  return stop;
}

// Two notes per city, played on inspection only.
const cityNotes: Record<string, [number, number]> = {
  伦敦: [294,440], 佛罗伦萨: [392,494], 莫斯科: [220,330], 京都: [659,880],
  上海: [440,554], 香港: [494,740], 纽约: [349,523], 切尔诺贝利: [185,196],
  死者之城: [165,247], 沉没的废墟: [330,220],
};
export function cityCue(name: string) {
  if (!cityNotes[name]) return;
  const ctx = voice(name);
  if (!ctx) return;
  const [base, echo] = cityNotes[name], at = ctx.currentTime + .01;
  hiss(ctx, at, .6, .035, 2*base, echo);
  tone(ctx, at, base, .75, 'sine', .058);
  tone(ctx, at + .12, echo, .64, 'sine', .035);
}
