use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    StoreGenerator(bool),
    StoreHardwareDisabled(bool),
    InitializeHardware,
    RefreshHardwareControls,
    NotifyShutdown(u32),
    ShutdownHardware,
    WriteProfile {
        file: String,
        section: String,
        key: String,
        value: MeasurementProfileValue,
    },
}

#[derive(Default)]
struct Host {
    events: Vec<Event>,
}

impl MeasurementOptionsHost for Host {
    fn store_generator_matching(&mut self, enabled: bool) {
        self.events.push(Event::StoreGenerator(enabled));
    }

    fn store_hardware_disabled(&mut self, disabled: bool) {
        self.events.push(Event::StoreHardwareDisabled(disabled));
    }

    fn initialize_hardware(&mut self) {
        self.events.push(Event::InitializeHardware);
    }

    fn refresh_hardware_controls(&mut self) {
        self.events.push(Event::RefreshHardwareControls);
    }

    fn notify_hardware_shutdown(&mut self, message: u32) {
        self.events.push(Event::NotifyShutdown(message));
    }

    fn shutdown_hardware(&mut self) {
        self.events.push(Event::ShutdownHardware);
    }

    fn write_profile(
        &mut self,
        file: &str,
        section: &str,
        key: &str,
        value: MeasurementProfileValue,
    ) {
        self.events.push(Event::WriteProfile {
            file: file.to_owned(),
            section: section.to_owned(),
            key: key.to_owned(),
            value,
        });
    }
}

#[derive(Default)]
struct Setup {
    requests: usize,
}

impl HardwareSetupAdapter for Setup {
    fn request_hardware_setup(&mut self) {
        self.requests += 1;
    }
}

fn profile(value: MeasurementProfileValue) -> Event {
    Event::WriteProfile {
        file: PROFILE_FILE.to_owned(),
        section: PROFILE_SECTION.to_owned(),
        key: PROFILE_KEY.to_owned(),
        value,
    }
}

#[test]
fn update_changes_working_check_boxes_without_applying_them() {
    let mut window = Window::default();

    window.update(Message::GeneratorMatchingChanged(true));
    window.update(Message::HardwareDisabledChanged(true));

    assert_eq!(
        window.working(),
        MeasurementOptions {
            generator_matching: true,
            hardware_disabled: true,
        }
    );
    assert_eq!(window.applied(), MeasurementOptions::default());
}

#[test]
fn form_create_loads_application_flags_and_help_context() {
    let mut window = Window::create_from_application_state(true, true);
    let expected = MeasurementOptions {
        generator_matching: true,
        hardware_disabled: true,
    };

    assert_eq!(window.working(), expected);
    assert_eq!(window.applied(), expected);
    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert_eq!(window.take_action(), None);
}

#[test]
fn fun_01b71000_enabling_stores_state_before_initialization_and_refresh() {
    let mut window = Window::new(MeasurementOptions {
        generator_matching: false,
        hardware_disabled: true,
    });
    window.update(Message::GeneratorMatchingChanged(true));
    window.update(Message::HardwareDisabledChanged(false));
    let mut host = Host::default();

    window.apply(&mut host);

    assert_eq!(
        host.events,
        [
            Event::StoreGenerator(true),
            Event::StoreHardwareDisabled(false),
            Event::InitializeHardware,
            Event::RefreshHardwareControls,
            profile(MeasurementProfileValue::Enabled),
        ]
    );
}

#[test]
fn fun_01b71000_disabling_notifies_and_stops_before_storing_state() {
    let mut window = Window::default();
    window.update(Message::HardwareDisabledChanged(true));
    let mut host = Host::default();

    window.apply(&mut host);

    assert_eq!(
        host.events,
        [
            Event::StoreGenerator(false),
            Event::NotifyShutdown(HARDWARE_SHUTDOWN_MESSAGE),
            Event::ShutdownHardware,
            Event::StoreHardwareDisabled(true),
            profile(MeasurementProfileValue::Disabled),
        ]
    );
}

#[test]
fn fun_01b71000_unchanged_hardware_skips_runtime_but_persists() {
    let mut window = Window::default();
    window.update(Message::GeneratorMatchingChanged(true));
    let mut host = Host::default();

    window.apply(&mut host);

    assert_eq!(
        host.events,
        [
            Event::StoreGenerator(true),
            profile(MeasurementProfileValue::Enabled),
        ]
    );
    assert_eq!(window.applied(), window.working());
}

#[test]
fn fun_01b712d0_setup_delegates_without_changing_options() {
    let options = MeasurementOptions {
        generator_matching: true,
        hardware_disabled: true,
    };
    let window = Window::new(options);
    let mut setup = Setup::default();

    window.open_hardware_setup(&mut setup);

    assert_eq!(setup.requests, 1);
    assert_eq!(window.working(), options);
    assert_eq!(window.applied(), options);
}
