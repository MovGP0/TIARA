// A reference runner for the upstream NuGet package. No TIARA API is involved.
using System.Globalization;
using SpiceSharp;
using SpiceSharp.Behaviors;
using SpiceSharp.Components;
using SpiceSharp.Components.ParallelComponents;
using SpiceSharp.Simulations;
using SpiceSharp.Simulations.IntegrationMethods;
using Noise = SpiceSharp.Simulations.Noise;

CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
if (args.Length != 1 && (args.Length != 2 || args[1] != "--legacy-temperature"))
    throw new ArgumentException("Expected output path and optional --legacy-temperature");
using var writer = new StreamWriter(args[0], false, new System.Text.UTF8Encoding(false));

// Match thermal voltage and MOS oxide capacitance in the comparison run.
// Leave the package and all Rust tolerances unchanged. Keep a second,
// unadjusted run for measuring the effect of the historical constants.
bool matchConstants = args.Length == 1;
const double matchedKelvin = 300.15 * (1.380649e-23 / 1.602176634e-19)
    / (1.3806226e-23 / 1.6021918e-19);
void MatchThermalVoltage(BiasingParameters p)
{
    if (matchConstants)
        p.NominalTemperature = p.Temperature = matchedKelvin;
}

var amplifier = new Circuit(
    new VoltageSource("V1", "in", "0", 9.0),
    new Resistor("R1", "in", "out", 1000),
    new Resistor("R2", "out", "0", 2000),
    new VoltageControlledVoltageSource("E1", "amp", "0", "out", "0", 1.5),
    new VoltageControlledCurrentSource("G1", "0", "drive", "amp", "out", 0.002),
    new VoltageSource("sense", "drive", "0", 0.0),
    new CurrentControlledCurrentSource("F1", "0", "fan", "sense", 0.85),
    new Resistor("load", "fan", "0", 1000),
    new CurrentControlledVoltageSource("H1", "monitor", "0", "sense", 12));

void WriteBias(ISimulation sim, double input) =>
    writer.WriteLine($"{input:R} {sim.GetVoltage("out"):R} {sim.GetCurrent("V1"):R} {sim.GetVoltage("fan"):R} {sim.GetVoltage("monitor"):R}");

var op = new OP("op");
foreach (int _ in op.Run(amplifier))
    WriteBias(op, 9.0);
var dc = new DC("dc", "V1", -5.0, 5.0, 0.01);
foreach (int _ in dc.Run(amplifier))
    WriteBias(dc, dc.GetCurrentSweepValue()[0]);

var filter = new Circuit(
    new VoltageSource("V1", "in", "0", 5.0).SetParameter("acmag", 2.0).SetParameter("acphase", 30.0),
    new Resistor("R1", "in", "a", 220),
    new Inductor("L1", "a", "out", 1e-3),
    new Capacitor("C1", "out", "0", 1e-7));
var ac = new AC("ac", new DecadeSweep(1, 1e7, 10));
foreach (int _ in ac.Run(filter, AC.ExportSmallSignal))
{
    var v = ac.GetComplexVoltage("out");
    var i = ac.GetComplexCurrent("V1");
    writer.WriteLine($"{ac.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
}

const double step = 1.0 / 65536;
foreach (var tran in new[] {
    new Transient("euler", new FixedEuler { Step = step, StopTime = 256 * step }),
    new Transient("trap", new FixedTrapezoidal { Step = step, StopTime = 256 * step })
})
{
    var network = new Circuit(
        new VoltageSource("V", "in", "0", new Sine(0, 1, 256)),
        new Resistor("R", "in", "mid", 100),
        new Inductor("L", "mid", "out", 0.01),
        new Capacitor("C", "out", "0", 1e-6));
    foreach (int _ in tran.Run(network, Transient.ExportTransient))
    {
        if (tran.Time <= 0.0) continue;
        writer.WriteLine($"{tran.Time:R} {tran.GetVoltage("in"):R} {tran.GetVoltage("mid"):R} {tran.GetVoltage("out"):R} {tran.GetCurrent("V"):R}");
    }
}

var waves = new Circuit(
    new VoltageSource("Vsin", "a", "0", new Sine(2, 1, 4, 0.125, 3, 30)),
    new VoltageSource("Vpulse", "b", "0", new Pulse(-1, 2, 0.125, 0.0625, 0.03125, 0.125, 0.25)),
    new VoltageSource("Vpwl", "c", "0", new Pwl { Points = [new Point(-1, 1), new Point(0.25, 3), new Point(0.75, -2)] }),
    new VoltageSource("Vam", "d", "0", new AM(3, -1, 2, 7, 0.125, 10, 25)),
    new VoltageSource("Vfm", "e", "0", new SFFM(1, 2, 7, 0.5, 2, 10, 25)));
var waveRun = new Transient("sources", new FixedEuler { Step = 1.0 / 128, StopTime = 1.0 });
foreach (int _ in waveRun.Run(waves, Transient.ExportTransient))
{
    if (waveRun.Time <= 0.0) continue;
    writer.WriteLine($"{waveRun.GetVoltage("a"):R} {waveRun.GetVoltage("b"):R} {waveRun.GetVoltage("c"):R} {waveRun.GetVoltage("d"):R} {waveRun.GetVoltage("e"):R}");
}


// Compare forward conduction, subthreshold bias, leakage and breakdown.
// Tighten the reference iteration tolerances for the numerical comparison.
foreach (double rail in new[] { -7.0, -1.0, 0.3, 5.0 })
{
    var model = new DiodeModel("Local").SetParameter("is", 2e-12).SetParameter("n", 1.0)
        .SetParameter("rs", 8.0).SetParameter("tt", 2e-9).SetParameter("cjo", 30e-12)
        .SetParameter("vj", 0.8).SetParameter("m", 0.4).SetParameter("bv", 5.0).SetParameter("ibv", 1e-3);
    var network = new Circuit(
        new VoltageSource("Vin", "rail", "0", rail).SetParameter("acmag", 1.0),
        new Resistor("R", "rail", "out", 1000),
        new Diode("D1", "out", "0", "Local"), model);
    var bias = new OP("diode-op");
    var response = new AC("diode-ac", new[] { 1.0, 1e5, 1e8 });
    foreach (var parameters in new[] { bias.BiasingParameters, response.BiasingParameters })
    {
        parameters.RelativeTolerance = 1e-11;
        parameters.AbsoluteTolerance = 1e-16;
        parameters.VoltageTolerance = 1e-13;
    }
    MatchThermalVoltage(bias.BiasingParameters);
    foreach (int _ in bias.Run(network))
        writer.WriteLine($"{rail:R} {bias.GetVoltage("out"):R} {bias.GetCurrent("Vin"):R} 0 0");
    MatchThermalVoltage(response.BiasingParameters);
    foreach (int _ in response.Run(network, AC.ExportSmallSignal))
    {
        var v = response.GetComplexVoltage("out");
        var i = response.GetComplexCurrent("Vin");
        writer.WriteLine($"{response.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
    }
}

// Compare carrier transport without a numerical shunt. The two
// implementations route that artificial current through different paths.
void MatchBipolar(BiasingParameters p)
{
    MatchThermalVoltage(p);
    if (matchConstants)
        p.Gmin = 0;
}

// The ideal supplies measure all three terminal currents independently.
// Bias the emitter above ground to catch accidental substrate connections.
foreach (double sign in new[] { 1.0, -1.0 })
foreach (int variant in new[] { 0, 1, 2, 3 })
foreach ((double be, double bc) in new[] { (-1.0, -3.0), (0.65, -2.0), (-1.0, 0.64), (0.71, 0.64), (0.78, -4.0) })
{
    double emitter = 1.25;
    double basis = emitter + sign * be;
    double collector = basis - sign * bc;
    var model = new BipolarJunctionTransistorModel("Local").SetParameter("pnp", sign < 0)
        .SetParameter("is", 2e-15).SetParameter("bf", 125.0).SetParameter("br", 3.0)
        .SetParameter("nf", 1.02).SetParameter("nr", 1.05)
        .SetParameter("vaf", 80.0).SetParameter("var", 30.0)
        .SetParameter("ikf", 0.003).SetParameter("ikr", 0.001)
        .SetParameter("ise", 2e-13).SetParameter("isc", 5e-14)
        .SetParameter("ne", 1.55).SetParameter("nc", 1.8);
    if (variant > 0)
        model.SetParameter("rc", 12.0).SetParameter("re", 1.5).SetParameter("rb", 100.0);
    if (variant > 1)
        model.SetParameter("rbm", 10.0);
    if (variant > 2)
        model.SetParameter("irb", 20e-6);
    var circuit = new Circuit(
        new VoltageSource("VC", "c", "0", collector),
        new VoltageSource("VB", "b", "0", basis).SetParameter("acmag", 1.0),
        new VoltageSource("VE", "e", "0", emitter),
        new BipolarJunctionTransistor("Q", "c", "b", "e", "0", "Local"), model);
    var bias = new OP("bjt-op");
    var response = new AC("bjt-ac", new[] { 1000.0 });
    foreach (var parameters in new[] { bias.BiasingParameters, response.BiasingParameters })
    {
        parameters.RelativeTolerance = 1e-11;
        parameters.AbsoluteTolerance = 1e-16;
        parameters.VoltageTolerance = 1e-13;
    }
    MatchBipolar(bias.BiasingParameters);
    foreach (int _ in bias.Run(circuit))
        writer.WriteLine($"{basis:R} {collector:R} {-bias.GetCurrent("VC"):R} {-bias.GetCurrent("VB"):R} {-bias.GetCurrent("VE"):R}");
    MatchBipolar(response.BiasingParameters);
    foreach (int _ in response.Run(circuit, AC.ExportSmallSignal))
    {
        var c = -response.GetComplexCurrent("VC");
        var b = -response.GetComplexCurrent("VB");
        writer.WriteLine($"{response.Frequency:R} {c.Real:R} {c.Imaginary:R} {b.Real:R} {b.Imaginary:R}");
    }
}

// Three-terminal dynamic model with split collector depletion charge.
// Measure supply currents, independently of internal property names.
foreach (double sign in new[] { 1.0, -1.0 })
{
    var model = new BipolarJunctionTransistorModel("Dynamic").SetParameter("pnp", sign < 0)
        .SetParameter("vaf", 75.0).SetParameter("ikf", 0.003)
        .SetParameter("rb", 90.0).SetParameter("rc", 4.0).SetParameter("re", 0.8)
        .SetParameter("tf", 4e-9).SetParameter("tr", 20e-9).SetParameter("ptf", 35.0)
        .SetParameter("xtf", 1.2).SetParameter("vtf", 1.5).SetParameter("itf", 100e-6)
        .SetParameter("cje", 12e-12).SetParameter("cjc", 8e-12).SetParameter("xcjc", 0.6)
        .SetParameter("fc", 0.45).SetParameter("mje", 0.4).SetParameter("mjc", 0.35)
        .SetParameter("vje", 0.8).SetParameter("vjc", 0.72);
    foreach (double vc in new[] { 2.0, 0.12 })
    {
        var network = new Circuit(
            new VoltageSource("VC","c","0", sign * vc),
            new VoltageSource("VB","b","0", sign * 0.76).SetParameter("acmag",1.0),
            new BipolarJunctionTransistor("Q","c","b","0","0","Dynamic"),model);
        var freq = new AC("bjt-cap", new[] { 1e4, 1e6, 1e8, 1e9 });
        freq.BiasingParameters.RelativeTolerance = 1e-11;
        freq.BiasingParameters.AbsoluteTolerance = 1e-16;
        freq.BiasingParameters.VoltageTolerance = 1e-13;
        MatchBipolar(freq.BiasingParameters);
        foreach (int _ in freq.Run(network, AC.ExportSmallSignal))
        {
            var c = -freq.GetComplexCurrent("VC");
            var b = -freq.GetComplexCurrent("VB");
            writer.WriteLine($"{freq.Frequency:R} {c.Real:R} {c.Imaginary:R} {b.Real:R} {b.Imaginary:R}");
        }
    }

    const double dt = 1.0 / 1073741824;
    foreach (var run in new[] {
        new Transient("euler-bjt", new FixedEuler { Step = dt, StopTime = 32 * dt }),
        new Transient("trap-bjt", new FixedTrapezoidal { Step = dt, StopTime = 32 * dt })
    })
    {
        var network = new Circuit(
            new VoltageSource("VC","c","0", 0.0),
            new VoltageSource("VB","b","0", new Sine(0, sign * 0.74, 33554432.0)),
            new BipolarJunctionTransistor("Q","c","b","0","0","Dynamic"),model);
        run.BiasingParameters.RelativeTolerance = 1e-11;
        run.BiasingParameters.AbsoluteTolerance = 1e-16;
        run.BiasingParameters.VoltageTolerance = 1e-13;
        MatchBipolar(run.BiasingParameters);
        foreach (int _ in run.Run(network, Transient.ExportTransient))
        {
            if (run.Time <= 0.0) continue;
            var c = -run.GetCurrent("VC");
            var b = -run.GetCurrent("VB");
            writer.WriteLine($"{run.Time:R} {run.GetVoltage("b"):R} {c:R} {b:R} {-b-c:R}");
        }
    }
}

// Restart at each breakpoint with the preceding accepted junction voltages.
double previousBase = 0.3;
foreach (double basis in new[] { 0.45, 0.6, 0.38, 0.2 })
{
    const double dt = 1.0 / 1073741824;
    var run = new Transient("junction-ic", new FixedEuler { Step = dt, StopTime = dt });
    run.TimeParameters.UseIc = true;
    var network = new Circuit(
        new VoltageSource("VC","c","0", 1.0),
        new VoltageSource("VB","b","0", basis),
        new BipolarJunctionTransistor("Q","c","b","0","0","Cap")
            .SetParameter("icvbe", previousBase).SetParameter("icvce", 1.0),
        new BipolarJunctionTransistorModel("Cap").SetParameter("cje", 10e-12).SetParameter("cjc", 3e-12));
    MatchBipolar(run.BiasingParameters);
    foreach (int _ in run.Run(network, Transient.ExportTransient))
    {
        if (run.Time <= 0.0) continue;
        var c = -run.GetCurrent("VC");
        var b = -run.GetCurrent("VB");
        writer.WriteLine($"{previousBase:R} {basis:R} {c:R} {b:R} {-b-c:R}");
    }
    previousBase = basis;
}


// Measure the current through a separate voltage source at each terminal.
// The substrate waveform crosses the junction knee in both directions.
foreach (double sign in new[] { 1.0, -1.0 })
{
    var model = new BipolarJunctionTransistorModel("Substrate").SetParameter("pnp", sign < 0)
        .SetParameter("rb", 60.0).SetParameter("rc", 15.0).SetParameter("re", 0.6)
        .SetParameter("cje", 10e-12).SetParameter("cjc", 6e-12).SetParameter("xcjc", 0.7)
        .SetParameter("cjs", 9e-12).SetParameter("vjs", 0.8).SetParameter("mjs", 0.45);
    Circuit Network(SpiceSharp.Entities.Entity substrate) => new Circuit(
        new VoltageSource("VC","c","0", sign),
        new VoltageSource("VB","b","0", sign * 0.7),
        new VoltageSource("VE","e","0", 0.0),
        substrate,
        new BipolarJunctionTransistor("Q","c","b","e","s","Substrate"), model);
    foreach (double bias in new[] { 0.0, 1.2 })
    {
        var network = Network(new VoltageSource("VS","s","0", sign * bias).SetParameter("acmag",1.0));
        var acSub = new AC("ac-substrate", new[] { 1e4, 1e6, 1e8, 1e9 });
        acSub.BiasingParameters.RelativeTolerance = 1e-11;
        acSub.BiasingParameters.AbsoluteTolerance = 1e-16;
        acSub.BiasingParameters.VoltageTolerance = 1e-13;
        MatchBipolar(acSub.BiasingParameters);
        foreach (int _ in acSub.Run(network, AC.ExportSmallSignal))
        {
            var c = -acSub.GetComplexCurrent("VC");
            var b = -acSub.GetComplexCurrent("VB");
            var e = -acSub.GetComplexCurrent("VE");
            var s = -acSub.GetComplexCurrent("VS");
            writer.WriteLine($"{acSub.Frequency:R} {c.Real:R} {b.Real:R} {e.Real:R} {s.Real:R}");
            writer.WriteLine($"{acSub.Frequency:R} {c.Imaginary:R} {b.Imaginary:R} {e.Imaginary:R} {s.Imaginary:R}");
        }
    }

    const double dt = 1.0 / 1073741824;
    foreach (var run in new[] {
        new Transient("euler-substrate", new FixedEuler { Step = dt, StopTime = 32 * dt }),
        new Transient("trap-substrate", new FixedTrapezoidal { Step = dt, StopTime = 32 * dt })
    })
    {
        var network = Network(new VoltageSource("VS","s","0",new Sine(sign * 0.9, sign * 0.5, 33554432.0)));
        run.BiasingParameters.RelativeTolerance = 1e-11;
        run.BiasingParameters.AbsoluteTolerance = 1e-16;
        run.BiasingParameters.VoltageTolerance = 1e-13;
        MatchBipolar(run.BiasingParameters);
        foreach (int _ in run.Run(network, Transient.ExportTransient))
        {
            if (run.Time <= 0.0) continue;
            var c = -run.GetCurrent("VC");
            var b = -run.GetCurrent("VB");
            var e = -run.GetCurrent("VE");
            var s = -run.GetCurrent("VS");
            writer.WriteLine($"{run.Time:R} {c:R} {b:R} {e:R} {s:R}");
        }
    }
}

// JFET currents are measured independently at all three external terminals.
foreach (double sign in new[] { 1.0, -1.0 })
foreach (var (tail, rd, rs) in new[] { (1.0, 0.0, 0.0), (0.65, 70.0, 45.0) })
{
    var model = new JFETModel("Gate");
    model.SetParameter("pjf", sign < 0).SetParameter("b", tail)
        .SetParameter("rd", rd).SetParameter("rs", rs)
        .SetParameter("lambda", 0.02).SetParameter("cgs", 2e-12).SetParameter("cgd", 1e-12);
    // SpiceSharp 3.2.3 leaves both series conductances at zero until calculated.
    // Set the model temperature before defaults capture it. Otherwise
    // the JFET capacitances are rescaled despite the matched bias.
    if (matchConstants)
        model.SetParameter("tnom", matchedKelvin - 273.15);
    model.Parameters.CalculateDefaults();
    Circuit Network(SpiceSharp.Entities.Entity drain, SpiceSharp.Entities.Entity gate) =>
        new Circuit(drain, gate, new VoltageSource("VS","s","0",0.0),
                    new JFET("J","d","g","s","Gate"), model);
    void WriteCurrents(ISimulation sim, double x, double y) =>
        writer.WriteLine($"{x:R} {y:R} {-sim.GetCurrent("VD"):R} {-sim.GetCurrent("VG"):R} {-sim.GetCurrent("VS"):R}");
    foreach (var (d,g) in new[] { (2.0,-3.0), (0.3,-1.0), (3.0,-1.0),
                                  (-0.3,-1.0), (-3.0,-4.0), (1.0,0.55) })
    {
        double vd = sign*d, vg = sign*g;
        var network = Network(new VoltageSource("VD","d","0",vd),
                              new VoltageSource("VG","g","0",vg).SetParameter("acmag",1.0));
        var bias = new OP("jf-op");
        bias.BiasingParameters.RelativeTolerance = 1e-11;
        bias.BiasingParameters.AbsoluteTolerance = 1e-16;
        bias.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(bias.BiasingParameters);
        foreach (int _ in bias.Run(network))
            WriteCurrents(bias, vd, vg);
        var small = new AC("jf-ac", new[] { 1e3, 1e6, 1e8 });
        small.BiasingParameters.RelativeTolerance = 1e-11;
        small.BiasingParameters.AbsoluteTolerance = 1e-16;
        small.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(small.BiasingParameters);
        foreach (int _ in small.Run(network, AC.ExportSmallSignal))
        {
            var id = -small.GetComplexCurrent("VD");
            var ig = -small.GetComplexCurrent("VG");
            var source = -small.GetComplexCurrent("VS");
            writer.WriteLine($"{small.Frequency:R} {vd:R} {id.Real:R} {ig.Real:R} {source.Real:R}");
            writer.WriteLine($"{small.Frequency:R} {vg:R} {id.Imaginary:R} {ig.Imaginary:R} {source.Imaginary:R}");
        }
    }
    // Start at zero bias. The held-bias startup discrepancy has a separate Rust regression.
    const double dt = 1.0 / 1073741824;
    foreach (var run in new[] {
        new Transient("euler-jf", new FixedEuler { Step = dt, StopTime = 32 * dt }),
        new Transient("trap-jf", new FixedTrapezoidal { Step = dt, StopTime = 32 * dt })
    })
    {
        var network = Network(new VoltageSource("VD","d","0",new Sine(0.0,sign*0.25,33554432.0)),
                              new VoltageSource("VG","g","0",new Sine(0.0,-sign*0.3,16777216.0)));
        run.BiasingParameters.RelativeTolerance = 1e-11;
        run.BiasingParameters.AbsoluteTolerance = 1e-16;
        run.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(run.BiasingParameters);
        foreach (int _ in run.Run(network, Transient.ExportTransient))
            if (run.Time > 0.0) WriteCurrents(run, run.Time, run.GetVoltage("g"));
    }
}

// MOS1. Measure all four terminals using independent ideal voltage sources.
foreach (double sign in new[] { 1.0, -1.0 })
{
    void WriteMos(ISimulation sim, double x) =>
        writer.WriteLine($"{x:R} {-sim.GetCurrent("VD"):R} {-sim.GetCurrent("VG"):R} {-sim.GetCurrent("VS"):R} {-sim.GetCurrent("VB"):R}");
    Mosfet1Model Model() {
        var model = new Mosfet1Model("Channel");
        model.SetParameter("pmos", sign < 0).SetParameter("vto", sign)
            .SetParameter("kp", 5e-5).SetParameter("lambda", 0.02)
            .SetParameter("gamma", 0.35).SetParameter("phi", 0.6)
            .SetParameter("cgso", 1e-8).SetParameter("cgdo", 2e-8);
        return model;
    }
    foreach (double r in new[] { 0.0, 20.0 })
    foreach (var (d,g,s) in new[] { (2.0,-0.5,0.0), (0.25,2.0,0.0), (3.0,2.0,0.0),
                                    (0.0,2.0,0.25), (0.0,2.0,3.0), (1.0,0.8,0.0) })
    {
        var model = Model();
        // Match Cox = 3.9 epsilon0 / TOX at the respective constants.
        // Leave the baseline at the physical 100 nm thickness. KP is explicit.
        const double matchedTox = 1e-7 * (8.854214871e-12 / 8.8541878188e-12);
        model.SetParameter("rd", r).SetParameter("rs", 2*r)
            .SetParameter("tox", matchConstants ? matchedTox : 1e-7)
            .SetParameter("cgbo", 3e-9).SetParameter("ld", 1e-6)
            .SetParameter("cbd", 1e-12).SetParameter("cbs", 2e-12);
        var network = new Circuit(
            new VoltageSource("VD","d","0",sign*d),
            new VoltageSource("VG","g","0",sign*g).SetParameter("acmag",1.0),
            new VoltageSource("VS","s","0",sign*s),
            new VoltageSource("VB","b","0",-0.25*sign),
            new Mosfet1("M","d","g","s","b","Channel")
                .SetParameter("w",20e-6).SetParameter("l",7e-6).SetParameter("m",2.0), model);
        var bias = new OP("mos-op");
        bias.BiasingParameters.RelativeTolerance = 1e-11;
        bias.BiasingParameters.AbsoluteTolerance = 1e-16;
        bias.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(bias.BiasingParameters);
        foreach (int _ in bias.Run(network))
            WriteMos(bias, sign*g);
        var small = new AC("mos-ac", new[] { 1e3, 1e6, 1e8 });
        small.BiasingParameters.RelativeTolerance = 1e-11;
        small.BiasingParameters.AbsoluteTolerance = 1e-16;
        small.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(small.BiasingParameters);
        foreach (int _ in small.Run(network, AC.ExportSmallSignal))
        {
            var id = -small.GetComplexCurrent("VD");
            var ig = -small.GetComplexCurrent("VG");
            var source = -small.GetComplexCurrent("VS");
            var bulk = -small.GetComplexCurrent("VB");
            writer.WriteLine($"{small.Frequency:R} {id.Real:R} {ig.Real:R} {source.Real:R} {bulk.Real:R}");
            writer.WriteLine($"{small.Frequency:R} {id.Imaginary:R} {ig.Imaginary:R} {source.Imaginary:R} {bulk.Imaginary:R}");
        }
    }
    // Constant GS/GD overlaps. CGBO and nonlinear charge have analytic tests.
    const double dt = 1.0 / 1073741824;
    foreach (var run in new[] {
        new Transient("euler-mos", new FixedEuler { Step = dt, StopTime = 32 * dt }),
        new Transient("trap-mos", new FixedTrapezoidal { Step = dt, StopTime = 32 * dt })
    })
    {
        var network = new Circuit(
            new VoltageSource("VD","d","0",sign*2.0),
            new VoltageSource("VG","g","0",new Sine(0.0,sign*2.0,16777216.0)),
            new VoltageSource("VS","s","0",0.0),
            new VoltageSource("VB","b","0",0.0),
            new Mosfet1("M","d","g","s","b","Channel"), Model());
        run.BiasingParameters.RelativeTolerance = 1e-11;
        run.BiasingParameters.AbsoluteTolerance = 1e-16;
        run.BiasingParameters.VoltageTolerance = 1e-13;
        MatchThermalVoltage(run.BiasingParameters);
        foreach (int _ in run.Run(network, Transient.ExportTransient))
            if (run.Time > 0.0) WriteMos(run, run.Time);
    }
}

// Scenario, yielded flag (zero for a sampler callback), pass, time and input voltage.
// The first invocation repeats the execution phase. The second uses Rerun.
{
    var network = new Circuit(new VoltageSource("V", "in", "0", 2.0), new Resistor("R", "in", "0", 1000));
    var bias = new OP("lifecycle");
    const int mask = Simulation.BeforeExecute | Simulation.AfterExecute | Simulation.Exports;
    foreach (int scenario in new[] { 1, 2 })
    {
        int pass = 0;
        var events = scenario == 1 ? bias.Run(network, mask) : bias.Rerun(mask);
        foreach (int flag in events)
        {
            double voltage = flag == OP.ExportOperatingPoint ? bias.GetVoltage("in") : 0.0;
            writer.WriteLine($"{scenario} {flag} {pass} 0 {voltage:R}");
            if (flag == Simulation.AfterExecute)
            {
                bias.Repeat = scenario == 1 && pass == 0;
                pass++;
            }
        }
    }
}

// Sampling starts at zero even when ordinary exports start later or are masked out.
foreach (int scenario in new[] { 3, 4 })
{
    const double dt = 1.0 / 16;
    var run = new Transient("sampling", new FixedEuler { Step = dt, StartTime = 2 * dt, StopTime = 4 * dt });
    void Record(int flag) => writer.WriteLine($"{scenario} {flag} 0 {run.Time:R} {run.GetVoltage("in"):R}");
    var network = new Circuit(
        new VoltageSource("V", "in", "0", new Sine(0.0, 1.0, 1.0)),
        new Resistor("R", "in", "0", 1000),
        new Sampler("sample", new[] { 0.0, dt, 2 * dt, 4 * dt }, (_, _) => Record(0)));
    foreach (int flag in run.Run(network, scenario == 3 ? Simulation.Exports : 0))
        Record(flag);
}

// 2,049 node voltages and one source current. Equal series and load
// resistances make the DC output half the input. AC exercises every shunt.
{
    const int sections = 2048;
    var ladder = new Circuit(new VoltageSource("V", "n0", "0", 0.0).SetParameter("acmag", 1.0));
    for (int k = 1; k <= sections; k++)
    {
        ladder.Add(new Resistor($"R{k}", $"n{k - 1}", $"n{k}", 16));
        ladder.Add(new Capacitor($"C{k}", $"n{k}", "0", 1e-9));
    }
    ladder.Add(new Resistor("load", $"n{sections}", "0", sections * 16));
    var bias = new DC("ladder-dc", "V", -2.0, 2.0, 1.0);
    foreach (int _ in bias.Run(ladder))
        writer.WriteLine($"{bias.GetCurrentSweepValue()[0]:R} {bias.GetVoltage("n512"):R} {bias.GetVoltage("n1024"):R} {bias.GetVoltage("n2048"):R} {bias.GetCurrent("V"):R}");
    var response = new AC("ladder-ac", new[] { 1.0, 2.0, 3.0, 4.0 });
    foreach (int _ in response.Run(ladder, AC.ExportSmallSignal))
    {
        var v = response.GetComplexVoltage("n2048");
        var i = response.GetComplexCurrent("V");
        writer.WriteLine($"{response.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
    }
}

// Two copies of the same board have different external loads. Probe both
// private taps and the local zero-volt current sensors through two scopes.
{
    var cell = new SubcircuitDefinition(new Circuit(
        new Resistor("R1", "a", "tap", 1000),
        new Resistor("R2", "tap", "0", 2000),
        new Capacitor("C", "tap", "0", 1e-6),
        new VoltageSource("sense", "tap", "b", 0.0)), "a", "b");
    var board = new SubcircuitDefinition(new Circuit(
        new Subcircuit("X", cell).Connect("in", "out"),
        new Resistor("R1", "out", "0", 4000)), "out", "in");
    var network = new Circuit(
        new VoltageSource("V", "rail", "0", 0.0).SetParameter("acmag", 1.0),
        new Subcircuit("X1", board).Connect("left", "rail"),
        new Subcircuit("X2", board).Connect("right", "rail"),
        new Resistor("load1", "left", "0", 4000),
        new Resistor("load2", "right", "0", 1000));

    var bias = new DC("nested-dc", "V", -2.0, 2.0, 1.0);
    var left = new RealVoltageExport(bias, new[] { "X1", "X", "tap" });
    var right = new RealVoltageExport(bias, new[] { "X2", "X", "tap" });
    var first = new RealCurrentExport(bias, new[] { "X1", "X", "sense" });
    var second = new RealCurrentExport(bias, new[] { "X2", "X", "sense" });
    foreach (int _ in bias.Run(network))
        writer.WriteLine($"{bias.GetCurrentSweepValue()[0]:R} {left.Value:R} {first.Value:R} {right.Value:R} {second.Value:R}");

    var response = new AC("nested-ac", new[] { 10.0, 100.0, 1000.0 });
    var probes = new[] { "X1", "X2" }.Select(name => (
        Tap: new ComplexVoltageExport(response, new[] { name, "X", "tap" }),
        Sensor: new ComplexCurrentExport(response, new[] { name, "X", "sense" }))).ToArray();
    foreach (int _ in response.Run(network, AC.ExportSmallSignal))
    {
        foreach (var probe in probes)
        {
            var v = probe.Tap.Value;
            var i = probe.Sensor.Value;
            writer.WriteLine($"{response.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
        }
    }
}

// All five grouped devices share a tap diagonal. The capacitors
// also share a right-hand-side location during backward Euler steps.
{
    static Circuit Grouped(SpiceSharp.Entities.IEntity drive)
    {
        var group = new SpiceSharp.Components.Parallel("PC1",
            new Resistor("R1", "in", "tap", 1000),
            new Resistor("R2", "ref", "tap", 2000),
            new Resistor("R3", "tap", "0", 2000),
            new Capacitor("C1", "tap", "0", 1e-6),
            new Capacitor("C2", "tap", "0", 2e-6));
        foreach (var behavior in new[] { typeof(IBiasingBehavior), typeof(IFrequencyBehavior), typeof(ITimeBehavior) })
            group.SetParameter("workdistributor", new KeyValuePair<Type, IWorkDistributor>(behavior, new TPLWorkDistributor()));
        return new Circuit(drive, new VoltageSource("V2", "ref", "0", 1.0), group);
    }

    void WriteGroup(ISimulation sim, double axis) =>
        writer.WriteLine($"{axis:R} {sim.GetVoltage("in"):R} {sim.GetVoltage("tap"):R} {sim.GetCurrent("V1"):R} {sim.GetCurrent("V2"):R}");

    var network = Grouped(new VoltageSource("V1", "in", "0", 0.0).SetParameter("acmag", 1.0));
    var bias = new DC("group-dc", "V1", -2.0, 2.0, 1.0);
    foreach (int _ in bias.Run(network))
        WriteGroup(bias, bias.GetCurrentSweepValue()[0]);
    var response = new AC("group-ac", new[] { 10.0, 100.0, 1000.0 });
    foreach (int _ in response.Run(network, AC.ExportSmallSignal))
    {
        var v = response.GetComplexVoltage("tap");
        var i = response.GetComplexCurrent("V1");
        writer.WriteLine($"{response.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
    }

    const double dt = 1.0 / 4096;
    var run = new Transient("group-step", new FixedEuler { Step = dt, StopTime = 16 * dt });
    foreach (int _ in run.Run(Grouped(new VoltageSource("V1", "in", "0", new Sine(0, 1, 256))), Transient.ExportTransient))
        if (run.Time > 0) WriteGroup(run, run.Time);
}

// Each level has its own solver, with a different pin order. The inner
// sensor measures both capacitor charging current and load current.
{
    static Circuit LocalNetwork(SpiceSharp.Entities.IEntity drive)
    {
        var cell = new SubcircuitDefinition(new Circuit(
            new VoltageSource("sense", "a", "meter", 0.0),
            new Resistor("feed", "meter", "tap", 670),
            new Capacitor("C", "tap", "0", 1e-6),
            new Resistor("tail", "tap", "b", 1000)), "a", "b");
        var board = new SubcircuitDefinition(new Circuit(
            new Resistor("feed", "in", "link", 330),
            new Subcircuit("B", cell, "link", "out").SetParameter("localsolver", true)), "out", "in");
        return new Circuit(drive,
            new Subcircuit("A", board, "load", "rail").SetParameter("localsolver", true),
            new Resistor("R", "load", "0", 2000));
    }

    string[] link = ["A", "link"], tap = ["A", "B", "tap"], sensor = ["A", "B", "sense"];
    var network = LocalNetwork(new VoltageSource("V", "rail", "0", 0.0).SetParameter("acmag", 1.0));
    var bias = new DC("local-dc", "V", -2.0, 2.0, 1.0);
    var dcLink = new RealVoltageExport(bias, link);
    var dcTap = new RealVoltageExport(bias, tap);
    var dcSensor = new RealCurrentExport(bias, sensor);
    foreach (int _ in bias.Run(network))
        writer.WriteLine($"{bias.GetCurrentSweepValue()[0]:R} {dcLink.Value:R} {dcTap.Value:R} {dcSensor.Value:R} {bias.GetVoltage("load"):R}");

    var response = new AC("local-ac", new[] { 10.0, 100.0, 1000.0 });
    var acTap = new ComplexVoltageExport(response, tap);
    var acSensor = new ComplexCurrentExport(response, sensor);
    var child = new SpiceSharp.Simulations.Base.Reference("A", "B");
    foreach (int _ in response.Run(network, AC.ExportSmallSignal))
    {
        // 3.2.3 updates A after each solve but leaves B one frequency behind.
        // Back-substitute B from A's current pin voltages before exporting.
        child.GetContainer(response).GetValue<IFrequencyUpdateBehavior>().Update();
        var v = acTap.Value;
        var i = acSensor.Value;
        writer.WriteLine($"{response.Frequency:R} {v.Real:R} {v.Imaginary:R} {i.Real:R} {i.Imaginary:R}");
    }

    const double dt = 1.0 / 4096;
    var run = new Transient("local-step", new FixedEuler { Step = dt, StopTime = 16 * dt });
    var timeLink = new RealVoltageExport(run, link);
    var timeTap = new RealVoltageExport(run, tap);
    var timeSensor = new RealCurrentExport(run, sensor);
    foreach (int _ in run.Run(LocalNetwork(new VoltageSource("V", "rail", "0", new Sine(0, 1, 256))), Transient.ExportTransient))
        if (run.Time > 0)
            writer.WriteLine($"{run.Time:R} {timeLink.Value:R} {timeTap.Value:R} {timeSensor.Value:R} {run.GetVoltage("load"):R}");
}

// Levels 2 and 3 share the four-terminal probes, biases and charge ramp.
// Keep each model's rows together in the same order as the Rust tests.
foreach (int level in new[] { 2, 3 })
foreach (double sign in new[] { 1.0, -1.0 })
{
    SpiceSharp.Entities.Entity Model(bool shortChannel = false, bool? badMos = null)
    {
        // Match Cox, the DELTA and UCRIT scales, depletion width and
        // surface charge using the same physical constants as the Rust run.
        double eps = matchConstants ? 8.854214871e-12 / 8.8541878188e-12 : 1;
        double charge = matchConstants ? 1.602176634e-19 / Constants.Charge : 1;
        SpiceSharp.Entities.Entity model;
        if (level == 2)
            model = new Mosfet2Model("Channel").SetParameter("lambda", 0.02)
                .SetParameter("ucrit", 5000.0/eps).SetParameter("uexp", 0.2);
        else
        {
            var mos3 = new Mosfet3Model("Channel");
            if (badMos is bool legacy)
            {
                mos3.Parameters.Version = SpiceSharp.Components.Mosfets.Level3.ModelParameters.Versions.NgSpice;
                mos3.Parameters.BadMos = legacy;
            }
            // Isolate channel currents from Spice3f5's linearized reverse
            // junctions. Its saturation derivatives omit some feedback and
            // mobility terms, so exercise ETA and THETA on DC sweeps.
            model = mos3.SetParameter("is", 1e-24);
            if (shortChannel)
                model.SetParameter("eta", 0.08).SetParameter("theta", 0.12).SetParameter("kappa", 0.35);
        }
        model.SetParameter("pmos", sign < 0).SetParameter("vto", sign*0.8)
            .SetParameter("kp", 5e-5)
            .SetParameter("gamma", 0.4).SetParameter("phi", 0.72)
            .SetParameter("ld", 1e-6).SetParameter("tox", 1e-7*eps)
            .SetParameter("delta", 0.6/eps).SetParameter("cgdo", 1e-8);
        if (shortChannel)
            model.SetParameter("nsub", 1e16*eps*charge).SetParameter("xj", 2.5e-7)
                .SetParameter("nfs", 5e10*charge);
        return model;
    }

    SpiceSharp.Entities.Entity Device(string source = "s", string body = "b")
    {
        SpiceSharp.Entities.Entity m;
        if (level == 2)
            m = new Mosfet2("M","d","g",source,body,"Channel");
        else
        {
            var mos3 = new Mosfet3("M") { Model = "Channel" };
            mos3.Connect("d", "g", source, body);
            m = mos3;
        }
        return m.SetParameter("w",20e-6).SetParameter("l",7e-6);
    }

    void Configure(BiasingParameters p)
    {
        p.RelativeTolerance = 1e-11;
        p.AbsoluteTolerance = 1e-16;
        p.VoltageTolerance = 1e-13;
        MatchThermalVoltage(p);
    }

    void Currents(ISimulation sim, double axis) =>
        writer.WriteLine($"{axis:R} {-sim.GetCurrent("VD"):R} {-sim.GetCurrent("VG"):R} {-sim.GetCurrent("VS"):R} {-sim.GetCurrent("VB"):R}");

    void Bias(double d, double g, double s, double b, bool shortChannel, double vmax = 0, bool? badMos = null)
    {
        SpiceSharp.Entities.IEntity Probe(string node, double v, string drive) =>
            new VoltageSource("V"+node.ToUpperInvariant(), node, "0", sign*v)
                .SetParameter("acmag", drive == node ? 1.0 : 0.0);
        Circuit Network(string drive) => new(
            Probe("d", d, drive), Probe("g", g, drive),
            Probe("s", s, drive), Probe("b", b, drive),
            Device(), Model(shortChannel, badMos).SetParameter("vmax", vmax));
        var op = new OP($"mos{level}-op");
        Configure(op.BiasingParameters);
        // Level3/Biasing.cs adds Gmin*v to both NgSpice junction
        // currents and again in the DC equivalent sources. Match the
        // net 1 pS shunt in the channel comparison only. The baseline
        // records both contributions at the original Gmin setting.
        if (matchConstants && badMos.HasValue)
            op.BiasingParameters.Gmin *= 0.5;
        foreach (int _ in op.Run(Network("")))
            Currents(op, sign*g);
        if (shortChannel) return;
        foreach (var drive in new[] { "g", "d", "b" })
        {
            var ac = new AC($"mos{level}-ac", new[] { 1e7 });
            Configure(ac.BiasingParameters);
            foreach (int _ in ac.Run(Network(drive), AC.ExportSmallSignal))
            {
                var id = -ac.GetComplexCurrent("VD");
                var ig = -ac.GetComplexCurrent("VG");
                var source = -ac.GetComplexCurrent("VS");
                var bulk = -ac.GetComplexCurrent("VB");
                writer.WriteLine($"{ac.Frequency:R} {id.Real:R} {ig.Real:R} {source.Real:R} {bulk.Real:R}");
                writer.WriteLine($"{ac.Frequency:R} {id.Imaginary:R} {ig.Imaginary:R} {source.Imaginary:R} {bulk.Imaginary:R}");
            }
        }
    }

    foreach (var (d,g,s,b) in new[] { (2.0,-0.5,0.0,-0.25), (0.25,2.0,0.0,-0.25),
        (3.0,2.5,0.0,-0.5), (0.0,2.0,0.25,-0.25), (0.0,2.5,3.0,-0.5), (1.0,1.1,0.0,-0.75) })
        Bias(d, g, s, b, false);
    foreach (var gate in new[] { 0.3, 0.65, 0.75, 0.9, 1.15, 2.4 })
        Bias(1.5, gate, 0.0, -0.25, true);
    foreach (var gate in new[] { 1.25, 2.0, 3.0 })
        Bias(3.0, gate, 0.0, -0.25, true, 1e5);
    if (level == 3)
        foreach (bool legacy in new[] { false, true })
            foreach (double drain in new[] { 0.15, 1.0, 3.0 })
                Bias(drain, 2.2, 0.0, -0.25, true, badMos: legacy);

    // Keep VGB fixed while the drain crosses the Meyer pinch-off boundary.
    const double dt = 1.0 / 1073741824;
    var run = new Transient($"mos{level}-step", new FixedEuler { Step = dt, StopTime = 16 * dt });
    Configure(run.BiasingParameters);
    var network = new Circuit(
        new VoltageSource("VD","d","0",new Sine(3*sign, -2.75*sign, 33554432.0)),
        new VoltageSource("VG","g","0",2.5*sign),
        new VoltageSource("VS","s","0",0.0),
        new VoltageSource("VB","b","0",-0.5*sign),
        Device(), Model());
    foreach (int _ in run.Run(network, Transient.ExportTransient))
        if (run.Time > 0) Currents(run, run.Time);

    // Keep the junction shot contribution negligible. Normalize thermal
    // power kT before converting the upstream V²/Hz to nV/√Hz.
    var noise = new Noise($"mos{level}-noise", "VG", "d", new[] { 1e3, 1e6, 1e9 });
    Configure(noise.BiasingParameters);
    double kt = matchConstants ? (1.380649e-23 * 300.15) / (Constants.Boltzmann * matchedKelvin) : 1;
    var ampModel = Model().SetParameter("is", 1e-24);
    // The exported spectrum gets scaled by kt. The empirical flicker law
    // has no kT factor, so cancel this normalization for KF alone.
    if (level == 3)
        ampModel.SetParameter("kf", 1e-28/kt).SetParameter("af", 1.5);
    var amp = new Circuit(
        new VoltageSource("VG","g","0",sign*2.5),
        new VoltageSource("VDD","supply","0",sign*4),
        new Resistor("R","supply","d",2000.0),
        Device("0", "0"), ampModel);
    var input = new InputNoiseDensityExport(noise);
    var output = new OutputNoiseDensityExport(noise);
    var gain = System.Numerics.Complex.Zero;
    foreach (int state in noise.Run(amp, Noise.ExportSmallSignal | Noise.ExportNoise))
        if (state == Noise.ExportSmallSignal)
            gain = noise.GetComplexVoltage("d");
        else
            writer.WriteLine($"{noise.Frequency:R} {gain.Real:R} {gain.Imaginary:R} {1e9*Math.Sqrt(input.Value*kt):R} {1e9*Math.Sqrt(output.Value*kt):R}");
}
