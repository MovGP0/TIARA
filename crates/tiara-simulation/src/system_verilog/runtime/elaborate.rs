use super::{
    Argument, BTreeMap, BTreeSet, Direction, Edge, Expr, Frame, Id, Kernel, Kind, Message, Module,
    Net, Op, Scope, Stmt, Thread, Value, diagnostic,
};
use crate::system_verilog::{Instance, Signal};

fn root<'a>(modules: &[&'a Module], top: &str) -> Result<&'a Module, String> {
    if !top.is_empty() {
        return modules
            .iter()
            .copied()
            .find(|m| m.name == top)
            .ok_or_else(|| format!("Unknown SystemVerilog top module '{top}'."));
    }
    let used: BTreeSet<_> = modules
        .iter()
        .flat_map(|m| m.instances.iter().map(|i| i.module.as_str()))
        .collect();
    let roots: Vec<_> = modules
        .iter()
        .filter(|m| !used.contains(m.name.as_str()))
        .collect();
    match roots.as_slice() {
        [only] => Ok(only),
        [] => Err("No SystemVerilog top module. Check for recursive instantiation.".into()),
        _ => Err("Multiple SystemVerilog top modules. Enter the test bench module name.".into()),
    }
}

struct Builder<'a> {
    modules: BTreeMap<&'a str, &'a Module>,
    path: Vec<&'a str>,
    bits: usize,
    remaining: usize,
}

impl<'a> Kernel<'a> {
    pub(super) fn elaborate(
        &mut self,
        modules: &'a [Module],
        top: &str,
    ) -> Result<&'a str, String> {
        let mut builder = Builder {
            modules: BTreeMap::new(),
            path: Vec::new(),
            bits: 0,
            remaining: 100_000,
        };
        for module in modules {
            if builder
                .modules
                .insert(module.name.as_str(), module)
                .is_some()
            {
                return Err(format!("Duplicate SystemVerilog module '{}'.", module.name));
            }
        }
        let main = root(&builder.modules.values().copied().collect::<Vec<_>>(), top)?;
        builder.expand(self, main, "", Scope::new())?;
        if self.nets.is_empty() {
            return Err("Declare at least one SystemVerilog signal to plot.".into());
        }
        Ok(&main.name)
    }
}

impl<'a> Builder<'a> {
    fn allocate(
        &mut self,
        machine: &mut Kernel<'a>,
        module: &'a Module,
        path: &str,
        mut scope: Scope<'a>,
    ) -> Result<BTreeMap<&'a str, &'a Signal>, String> {
        let mut declarations = BTreeMap::new();
        for signal in &module.signals {
            if declarations.insert(signal.name.as_str(), signal).is_some() {
                return Err(diagnostic(
                    signal.pos,
                    &format!("Duplicate signal '{}'.", signal.name),
                ));
            }
            if let Some(&net) = scope.get(signal.name.as_str()) {
                // Aliased ports inherit the initial state of the driving side.
                // A variable in a child starts X even when connected to a wire.
                if signal.direction == Direction::Output {
                    machine.nets[net].value = if signal.wire {
                        Value::high_z(signal.width)
                    } else {
                        Value::unknown(signal.width)
                    };
                }
                continue;
            }
            if !(1..=64).contains(&signal.width) {
                return Err(diagnostic(
                    signal.pos,
                    "Use unsigned signals of 1 to 64 bits.",
                ));
            }
            self.bits += signal.width;
            if self.bits > 512 {
                return Err(diagnostic(
                    signal.pos,
                    "SystemVerilog waveform limit is 512 bits.",
                ));
            }
            let name = format!("{path}{}", signal.name);
            if name.len() > 200 {
                return Err(diagnostic(
                    signal.pos,
                    "Signal path exceeds 200 characters.",
                ));
            }
            scope.insert(&signal.name, machine.nets.len());
            machine.nets.push(Net {
                name,
                driver: None,
                watchers: BTreeMap::new(),
                value: if signal.wire {
                    Value::high_z(signal.width)
                } else {
                    Value::unknown(signal.width)
                },
            });
        }
        let index = machine.scopes.len();
        machine.scopes.push(scope);
        for signal in &module.signals {
            if let Some(expr) = &signal.initial {
                let net = machine.scopes[index][signal.name.as_str()];
                let value = machine
                    .eval(index, expr, Some(signal.width))
                    .map_err(|why| diagnostic(signal.pos, &why))?;
                machine.nets[net].value = value;
            }
        }
        Ok(declarations)
    }

    fn expand(
        &mut self,
        machine: &mut Kernel<'a>,
        module: &'a Module,
        path: &str,
        scope: Scope<'a>,
    ) -> Result<(), String> {
        if self.path.contains(&module.name.as_str()) {
            return Err(format!("Recursive instantiation of '{}'.", module.name));
        }
        if self.path.len() >= 32 || machine.scopes.len() >= 256 || path.len() > 180 {
            return Err("SystemVerilog instance hierarchy too large.".into());
        }
        self.path.push(&module.name);
        let index = machine.scopes.len();
        let declarations = self.allocate(machine, module, path, scope)?;
        for process in &module.processes {
            if machine.threads.len() >= 4096 {
                return Err(diagnostic(process.pos, "Too many SystemVerilog processes."));
            }
            let scope = &machine.scopes[index];
            let mut check = Check {
                scope,
                declarations: &declarations,
                inputs: BTreeSet::new(),
                outputs: BTreeSet::new(),
                kind: &process.kind,
                remaining: &mut self.remaining,
            };
            if let Kind::FlipFlop(edges) = &process.kind {
                check
                    .edges(edges)
                    .map_err(|why| diagnostic(process.pos, &why))?;
            }
            check.statement(&process.body)?;
            for &net in &check.outputs {
                let signal = &mut machine.nets[net];
                if signal.driver.replace(machine.threads.len()).is_some() {
                    return Err(diagnostic(
                        process.pos,
                        &format!("Multiple SystemVerilog drivers for '{}'.", signal.name),
                    ));
                }
            }
            if matches!(process.kind, Kind::Continuous(_))
                && !check.inputs.is_disjoint(&check.outputs)
            {
                return Err(diagnostic(
                    process.pos,
                    "Continuous self-feedback is unsupported.",
                ));
            }
            let sensitivity = check.inputs.difference(&check.outputs).copied().collect();
            machine.threads.push(Thread {
                process,
                scope: index,
                unit_ps: module.unit_ps,
                stack: vec![Frame::Statement(&process.body)],
                subscriptions: vec![],
                sensitivity,
                pending: None,
            });
        }
        let mut names = BTreeSet::new();
        for instance in &module.instances {
            if !names.insert(&instance.name) || declarations.contains_key(instance.name.as_str()) {
                return Err(diagnostic(
                    instance.pos,
                    &format!("Duplicate instance '{}'.", instance.name),
                ));
            }
            let child = self
                .modules
                .get(instance.module.as_str())
                .copied()
                .ok_or_else(|| {
                    diagnostic(
                        instance.pos,
                        &format!("Unknown module '{}'.", instance.module),
                    )
                })?;
            let ports = bind(instance, child, &machine.scopes[index], &declarations)
                .map_err(|why| diagnostic(instance.pos, &why))?;
            self.expand(machine, child, &format!("{path}{}.", instance.name), ports)?;
        }
        self.path.pop();
        Ok(())
    }
}

fn bind<'a>(
    instance: &Instance,
    child: &'a Module,
    parent: &Scope<'_>,
    declarations: &BTreeMap<&str, &Signal>,
) -> Result<Scope<'a>, String> {
    let ports: Vec<_> = child
        .signals
        .iter()
        .filter(|s| s.direction != Direction::Local)
        .collect();
    if ports.len() != instance.ports.len() {
        return Err(format!(
            "Connect exactly {} ports on '{}'.",
            ports.len(),
            instance.name
        ));
    }
    let mut scope = Scope::new();
    let named = instance.ports.first().is_some_and(|p| p.0.is_some());
    for (index, (formal, actual)) in instance.ports.iter().enumerate() {
        if formal.is_some() != named {
            return Err("Cannot mix positional and named port connections.".into());
        }
        let pin = if let Some(name) = formal {
            ports
                .iter()
                .copied()
                .find(|s| s.name == *name)
                .ok_or_else(|| format!("Unknown port '{name}' on '{}'.", child.name))?
        } else {
            ports[index]
        };
        let signal = declarations
            .get(actual.as_str())
            .ok_or_else(|| format!("Unknown connected signal '{actual}'."))?;
        if signal.width != pin.width {
            return Err(format!(
                "Width mismatch between '{}' and '{actual}'.",
                pin.name
            ));
        }
        if signal.direction == Direction::Input && pin.direction == Direction::Output {
            return Err(format!("Instance cannot drive input '{actual}'."));
        }
        if signal.initial.is_some() && pin.direction == Direction::Output {
            return Err(format!(
                "Output '{actual}' cannot also have a declaration initializer."
            ));
        }
        if scope
            .insert(pin.name.as_str(), parent[actual.as_str()])
            .is_some()
        {
            return Err(format!("Duplicate connection for '{}'.", pin.name));
        }
    }
    Ok(scope)
}

struct Check<'a, 'b> {
    scope: &'b Scope<'a>,
    declarations: &'b BTreeMap<&'a str, &'a Signal>,
    inputs: BTreeSet<Id>,
    outputs: BTreeSet<Id>,
    kind: &'a Kind,
    remaining: &'b mut usize,
}

impl Check<'_, '_> {
    fn signal(&self, name: &str) -> Result<Id, String> {
        self.scope
            .get(name)
            .copied()
            .ok_or_else(|| format!("Unknown signal '{name}'."))
    }

    fn reads(&mut self, expr: &Expr) -> Result<(), String> {
        for name in expr.names() {
            let net = self.signal(name)?;
            self.inputs.insert(net);
        }
        Ok(())
    }

    fn edges(&self, edges: &[Edge]) -> Result<(), String> {
        if edges.is_empty() {
            return Err("An event control needs at least one signal.".into());
        }
        for edge in edges {
            self.signal(&edge.name)?;
        }
        Ok(())
    }

    fn message(&mut self, message: &Message) -> Result<(), String> {
        for arg in &message.args {
            if let Argument::Value(expr) = arg {
                self.reads(expr)?;
            }
        }
        Ok(())
    }

    fn statement(&mut self, stmt: &Stmt) -> Result<(), String> {
        *self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or("Too many expanded SystemVerilog statements.")?;
        let sync = matches!(self.kind, Kind::FlipFlop(_) | Kind::Comb);
        let fail = |why: &str| diagnostic(stmt.pos, why);
        match &stmt.op {
            Op::Block(body) => {
                for child in body {
                    self.statement(child)?;
                }
            }
            Op::If(expr, yes, no) => {
                self.reads(expr).map_err(|s| fail(&s))?;
                self.statement(yes)?;
                if let Some(no) = no {
                    self.statement(no)?;
                }
            }
            Op::Assign {
                name,
                value,
                nonblocking,
                delay_ps,
            } => {
                let net = self.signal(name).map_err(|s| fail(&s))?;
                let signal = self.declarations[name.as_str()];
                if signal.direction == Direction::Input {
                    return Err(fail(&format!("Cannot drive input '{name}'.")));
                }
                if signal.wire && !matches!(self.kind, Kind::Continuous(_)) {
                    return Err(fail(&format!(
                        "Procedural assignment to wire '{name}'. Declare logic instead."
                    )));
                }
                if matches!(self.kind, Kind::Comb) && (*nonblocking || *delay_ps != 0) {
                    return Err(fail(
                        "Use blocking assignments without delays in always_comb.",
                    ));
                }
                if sync && !nonblocking && *delay_ps != 0 {
                    return Err(fail("Blocking delays are unsupported in always_ff."));
                }
                self.outputs.insert(net);
                self.reads(value).map_err(|s| fail(&s))?;
            }
            Op::Delay(..) | Op::Wait(..) if sync => {
                return Err(fail(
                    "Nested timing controls are unsupported in always_ff and always_comb.",
                ));
            }
            Op::Wait(edges, body) => {
                self.edges(edges).map_err(|s| fail(&s))?;
                self.statement(body)?;
            }
            Op::Repeat(_, body) | Op::Forever(body) | Op::Delay(_, body) => self.statement(body)?,
            Op::Assert(expr, message) => {
                self.reads(expr).map_err(|s| fail(&s))?;
                if let Some(message) = message {
                    self.message(message).map_err(|s| fail(&s))?;
                }
            }
            Op::Print(message) => self.message(message).map_err(|s| fail(&s))?,
            Op::Finish | Op::Empty => {}
        }
        Ok(())
    }
}
