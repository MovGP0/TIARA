import type { Tick } from "./powerClock";
import type { View } from "./types";
import { defaultBurst, defaultSweep, type Timing, type Waveform } from "./generatorTypes";
import { activeOutput } from "./digitalTypes";

type Sample = Extract<View, { state: "live" }>;
type Row = [number, string, Tick, number, number | string, string];
const limit = 65536;

function recordTiming(c: Waveform, live: Timing | undefined, write: (value: string | number, unit: string) => void)
{
  const sweep = c.sweep ?? defaultSweep;
  const burst = c.burst ?? defaultBurst;
  const { trigger, falling } = c.mode === "sweep" ? sweep : burst;
  write(trigger, "trigger");
  if (trigger === "external")
  {
    write(Number(falling), c.mode === "burst" && burst.kind === "gated" ? "active_low" : "falling_edge");
    if (live) { write(Number(live.externalHigh), "external_high"); }
  }
  if (live)
  {
    write(live.state, "state");
    if (live.frequencyHz != null) { write(live.frequencyHz, "instant_Hz"); }
  }
  if (c.mode === "sweep")
  {
    write(sweep.kind, "sweep");
    write(c.stopHz, "stop_Hz");
    write(c.sweepSeconds, "sweep_s");
    if (sweep.kind === "step") { write(sweep.points, "points"); }
    write(sweep.startHoldSeconds, "start_hold_s");
    write(sweep.stopHoldSeconds, "stop_hold_s");
    write(sweep.returnSeconds, "return_s");
    write(sweep.markerHz ?? (c.frequencyHz + c.stopHz) / 2, "marker_Hz");
    if (live?.markerSeconds != null)
    {
      write(live.markerSeconds, "marker_s");
      write(Number(live.markerHigh), "marker_high");
    }
    return;
  }
  write(burst.kind, "burst");
  if (burst.kind === "finite")
  {
    write(c.burstCycles, "cycles");
    if (trigger === "internal") { write(c.burstPeriodSeconds, "burst_period_s"); }
  }
  if (burst.kind !== "gated") { write(burst.delaySeconds, "delay_s"); }
  write(burst.idle, "idle");
  if (burst.idle === "point") { write(burst.idlePoint, "idle_point"); }
}

/** Bounded data owned by a schematic device. Never retain solver snapshots or UI elements here. */
export class Recording
{
  private readonly rows: Row[] = [];
  private start = 0;
  private sequence = 0;
  private cursor?: number;
  private counterPs?: number;
  private dcCursor?: Tick;
  private lastTrace?: string;
  private lastInstance?: string;
  private batch = 0;

  get length() { return this.rows.length; }
  get wrapped() { return this.sequence > limit; }

  clear()
  {
    this.rows.length = this.start = this.sequence = this.batch = 0;
    this.resetCursor();
  }

  private resetCursor()
  {
    this.dcCursor = this.lastInstance = this.cursor = this.counterPs = this.lastTrace = undefined;
  }

  csv()
  {
    const lines = ["capture,axis,position,channel,value,unit"];
    for (let i = 0; i < this.length; i++)
    {
      lines.push(this.rows[(this.start + i) % limit].join(","));
    }
    return lines.join("\n") + "\n";
  }

  private add(axis: string, position: Tick, channel: number, value: number | string, unit: string)
  {
    const row: Row = [this.batch, axis, position, channel, value, unit];
    if (this.length < limit) { this.rows.push(row); }
    else { this.rows[this.start] = row; this.start = (this.start + 1) % limit; }
    this.sequence++;
  }

  append({ device: d, measurements, lastPs }: Sample)
  {
    if (this.lastInstance !== d.instance)
    {
      this.resetCursor();
      this.lastInstance = d.instance;
    }
    const before = this.sequence;
    const add = (value: number | boolean, unit: string, channel = 1, position: Tick = this.batch, axis = "sample") =>
      this.add(axis, position, channel, Number(value), unit);
    const fresh = (at: number) => this.cursor === undefined || at > this.cursor;
    // Browsing stopped frames must never append replayed samples to CSV.
    if (d.scope?.frames?.selected != null) { return false; }
    const scope = d.scope?.capture;
    const signal = d.signal?.capture;
    const logic = d.analyzer?.capture;
    if (scope?.timesSeconds)
    {
      const times = scope.timesSeconds;
      const end = times.at(-1);
      if (end !== undefined && this.cursor !== undefined && end < this.cursor) { this.cursor = undefined; }
      scope.channels.forEach((trace, ch) => trace?.volts.forEach((v, i) => {
        if (fresh(times[i])) { add(v, d.scope?.settings.channels[ch].unit ?? "V", ch + 1, times[i], "seconds"); }
      }));
      this.cursor = end;
    }
    else if (scope && scope.startSeconds !== this.cursor)
    {
      this.cursor = scope.startSeconds;
      scope.channels.forEach((trace, ch) => trace?.volts.forEach((v, i) =>
        add(v, d.scope?.settings.channels[ch].unit ?? "V", ch + 1, scope.startSeconds + i * scope.stepSeconds, "seconds")));
    }
    if (signal && signal.startPs !== this.cursor)
    {
      this.cursor = signal.startPs;
      signal.volts.forEach((v, i) => add(v, "V", 1, signal.startPs + i * signal.stepPs, "ps"));
    }
    if (logic && logic.startPs !== this.cursor)
    {
      this.cursor = logic.startPs;
      logic.channels.forEach((transitions, ch) => transitions.forEach(t => this.add("ps", t.atPs, ch, t.level, "logic")));
    }
    if (d.xy)
    {
      const last = d.xy.points.at(-1);
      if (!last || this.cursor !== undefined && last.atPs < this.cursor) { this.cursor = undefined; }
      for (const point of d.xy.points)
      {
        if (!fresh(point.atPs)) { continue; }
        this.cursor = point.atPs;
        if (d.xy.settings.axis === "signal") { add(point.x, "V", 1, point.atPs, "ps"); }
        add(point.y, "V", 2, point.atPs, "ps");
      }
    }
    const sweep = d.network?.trace?.points ?? d.spectrum?.trace?.bins;
    if (sweep)
    {
      const signature = JSON.stringify([d.spectrum?.normalized, sweep]);
      if (this.lastTrace !== signature)
      {
        this.lastTrace = signature;
        for (const pt of sweep)
        {
          if ("dbm" in pt)
          {
            if (pt.dbm !== null) { add(pt.dbm, d.spectrum?.normalized ? "dB" : "dBm", 1, pt.frequencyHz, "Hz"); }
          }
          else
          {
            add(pt.real, "real", 1, pt.frequencyHz, "Hz");
            add(pt.imaginary, "imag", 1, pt.frequencyHz, "Hz");
          }
        }
      }
    }
    if (d.meter)
    {
      // A shared scope or a faster meter can publish many snapshots of
      // the same completed conversion. Only log the display that changed.
      const { schedule, held, reading, secondary } = d.meter;
      const at = schedule?.lastReadingPs;
      if (schedule && at == null) { this.dcCursor = undefined; }
      else if (at != null && at !== this.dcCursor)
      {
        this.dcCursor = at;
        const sample = schedule?.secondary ? secondary : reading;
        if (sample?.type === "value" && !held) { add(sample.value, sample.unit, schedule?.secondary ? 2 : 1, at, "ps"); }
      }
      else if (!schedule && !held && reading.type === "value") { add(reading.value, reading.unit); }
    }
    for (const m of measurements)
    {
      if ((m.type === "voltmeter" || m.type === "ammeter") && !m.held && m.reading.type === "frequency")
      {
        add(m.reading.hertz, "Hz");
      }
      if ((m.type === "voltmeter" || m.type === "ammeter") && !m.held && m.reading.type === "value")
      {
        if ("volts" in m.reading) { add(m.reading.volts, "V"); }
        else { add(m.reading.amperes, "A"); }
      }
      const z = m.type === "finite" ? m.impedance : m.type === "lcr" ? m.panel.display?.impedance : null;
      if (z) { add(z.real, "ohm_real"); add(z.imaginary, "ohm_imag"); }
    }
    const power = d.load ?? d.supply;
    if (power && lastPs !== null && (lastPs === undefined || lastPs !== this.dcCursor))
    {
      this.dcCursor = lastPs;
      power.readings.forEach((r, i) =>
      {
        if (["off", "open", "waiting"].includes(r.state)) { return; }
        const axis = lastPs === undefined ? "sample" : "ps";
        add(r.volts, "V", i + 1, lastPs, axis);
        add(r.amperes, "A", i + 1, lastPs, axis);
        add(r.watts, "W", i + 1, lastPs, axis);
      });
    }
    else if (power && lastPs === null) { this.dcCursor = undefined; }
    // Sources expose drive settings, not measured output voltages.
    const counter = d.generator?.counter;
    if (counter?.reading && counter.atPs != null && counter.atPs !== this.counterPs)
    {
      this.counterPs = counter.atPs;
      const reading = counter.reading;
      add(reading.frequencyHz, "Hz", 3, counter.atPs, "ps");
      add(reading.periodSeconds, "period_s", 3, counter.atPs, "ps");
      add(reading.dutyPercent, "duty_%", 3, counter.atPs, "ps");
      add(reading.positiveSeconds, "positive_s", 3, counter.atPs, "ps");
      add(reading.negativeSeconds, "negative_s", 3, counter.atPs, "ps");
    }
    d.generator?.settings.channels.forEach((c, i) =>
    {
      if (!d.generator?.enabled[i]) { return; }
      const channel = i + 1;
      const { coupling, track = "off" } = d.generator.settings;
      const write = (value: string | number, unit: string) =>
        this.add(lastPs == null ? "sample" : "ps", lastPs ?? this.batch, channel, value, unit);
      const sync = d.generator.settings.syncOutputs?.[i];
      if (sync && d.generator.syncConnected?.[i] && d.generator.syncAvailable?.[i])
      {
        write(Number(sync.enabled), "sync_enabled");
        if (sync.enabled)
        {
          write(Number(sync.inverted), "sync_inverted");
          if (d.generator.syncDelayAllowed?.[i]) { write(sync.delaySeconds, "sync_delay_s"); }
        }
      }
      const polarity = i === 1 && track === "invert" ? -1 : 1;
      if (track !== "off")
      {
        write(track, "track");
        write(polarity, "track_sign");
      }
      if (c.shape === "dc") { add(polarity * c.offsetVolts, "set_V", channel); return; }
      if (coupling)
      {
        for (const axis of ["frequency", "amplitude", "phase"] as const)
        {
          const relation = coupling[axis];
          if (!relation.enabled) { continue; }
          const unit = { frequency: "Hz", amplitude: "Vpp", phase: "deg" }[axis];
          write(relation.value, axis + (relation.kind === "ratio" ? "_ratio" : "_deviation_" + unit));
        }
      }
      if (track !== "off" || coupling?.phase.enabled) { write(c.phaseDegrees, "set_deg"); }
      if (track !== "off") { write(polarity * c.offsetVolts, "offset_V"); }
      if (c.shape === "arbitrary" && c.sampleRateHz)
      {
        add(c.sampleRateHz, "set_Sa/s", channel);
        add(c.sampleRateHz / c.samples.length, "set_Hz", channel);
      }
      else if (c.shape === "noise") { add(c.noiseSeed ?? 1, "seed", channel); }
      else { add(c.frequencyHz, "set_Hz", channel); }
      add(c.amplitudeVpp, "set_Vpp", channel);
      if (c.shape === "pulse")
      {
        add(c.dutyPercent / (100 * c.frequencyHz), "width_s", channel);
        add(c.riseSeconds ?? 10e-9, "rise_s", channel);
        add(c.fallSeconds ?? 10e-9, "fall_s", channel);
      }
      if (c.mode === "sweep" || c.mode === "burst")
      {
        recordTiming(c, d.generator.timing?.[i], write);
      }
      if (c.mode === "modulation" && c.modulation)
      {
        const m = c.modulation;
        if (m.source === "external") { add(m.externalRateHz, m.kind + "_external_Sa/s", channel); }
        else { add(m.rateHz, m.kind + "_Hz", channel); }
        switch (m.kind)
        {
          case "am": add(m.depthPercent, m.suppressed ? "dsb_sc_%" : "depth_%", channel); break;
          case "fm": add(m.deviationHz, "deviation_Hz", channel); break;
          case "pm": add(m.deviationDegrees, "deviation_deg", channel); break;
          case "pwm": add(m.widthDeviationSeconds, "deviation_s", channel); break;
          case "ask": add(m.alternateVpp, "alternate_Vpp", channel); break;
          case "fsk": add(m.hopHz, "hop_Hz", channel); break;
          case "psk": add(m.alternateDegrees, "alternate_deg", channel); break;
        }
        if (m.kind === "ask" || m.kind === "fsk" || m.kind === "psk")
        { add(Number(m.inverted), "inverted", channel); }
      }
      if (c.sum?.enabled)
      {
        add(c.sum.frequencyHz, "sum_" + c.sum.source + "_Hz", channel);
        add(c.sum.ratioPercent, "sum_%", channel);
      }
      const rms = d.generator.rmsVolts?.[i];
      const dbm = d.generator.dbm?.[i];
      if (rms != null) { add(rms, "set_Vrms", channel); }
      if (dbm != null) { add(dbm, "set_dBm", channel); }
    });
    if (d.rf?.enabled && d.rf.frequencyHz != null) { add(d.rf.frequencyHz, "set_Hz"); add(d.rf.levelDbm ?? d.rf.settings.levelDbm, "set_dBm"); }
    if (d.rf?.lfEnabled && d.rf.settings.lf)
    {
      const { frequencyHz, volts } = d.rf.settings.lf;
      add(frequencyHz, "set_Hz", 2);
      add(volts, frequencyHz === 0 ? "set_V" : "set_Vpk", 2);
    }
    if (d.pattern?.running)
    {
      const settings = d.pattern.settings;
      for (let i = 0; i < 18; i++)
      {
        if (!activeOutput(settings, i)) { continue; }
        const protocol = settings.protocol?.kind ?? "lanes";
        if (protocol !== "lanes")
        {
          this.add("pattern", this.batch, i, settings.clockHz, protocol + "_Hz");
          this.add("pattern", this.batch, i, settings.memory?.count ?? 2, protocol + "_bytes");
          continue;
        }
        const lane = settings.lanes[i];
        this.add("pattern", this.batch, i, lane.kind === "data" ? lane.bits : settings.length, lane.kind);
      }
    }
    if (before !== this.sequence) { this.batch++; }
    return before !== this.sequence;
  }
}
