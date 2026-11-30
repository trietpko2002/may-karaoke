class MayPitchShifter extends AudioWorkletProcessor {
  constructor() {
    super();
    this.semitones = 0;
    this.phase = 0;
    this.minDelay = Math.max(32, Math.floor(sampleRate * 0.025));
    this.range = Math.max(128, Math.floor(sampleRate * 0.12));
    this.size = this.minDelay + this.range + 8;
    this.buffers = [];
    this.writeIndex = 0;
    this.port.onmessage = (event) => {
      if (typeof event.data?.semitones === 'number') this.semitones = Math.max(-12, Math.min(12, event.data.semitones));
    };
  }
  process(inputs, outputs) {
    const input = inputs[0];
    const output = outputs[0];
    if (!input || !input.length || !input[0]) return true;
    while (this.buffers.length < output.length) this.buffers.push(new Float32Array(this.size));
    const ratio = Math.pow(2, this.semitones / 12);
    const shifted = Math.abs(this.semitones) > 0.01;
    const frames = output[0].length;
    for (let i = 0; i < frames; i++) {
      if (shifted) {
        this.phase += (1 - ratio) / this.range;
        this.phase -= Math.floor(this.phase);
      }
      for (let channel = 0; channel < output.length; channel++) {
        const src = input[Math.min(channel, input.length - 1)];
        const ring = this.buffers[channel];
        const sample = src ? (src[i] || 0) : 0;
        ring[this.writeIndex] = sample;
        if (!shifted) {
          output[channel][i] = sample;
        } else {
          const p1 = this.phase;
          const p2 = (p1 + 0.5) % 1;
          const d1 = this.minDelay + p1 * this.range;
          const d2 = this.minDelay + p2 * this.range;
          const r1 = (this.writeIndex - Math.floor(d1) + this.size) % this.size;
          const r2 = (this.writeIndex - Math.floor(d2) + this.size) % this.size;
          const w1 = 1 - Math.abs(2 * p1 - 1);
          const w2 = 1 - w1;
          output[channel][i] = ring[r1] * w1 + ring[r2] * w2;
        }
      }
      this.writeIndex = (this.writeIndex + 1) % this.size;
    }
    return true;
  }

}
registerProcessor('may-pitch-shifter', MayPitchShifter);
