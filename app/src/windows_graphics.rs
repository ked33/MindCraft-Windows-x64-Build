//! Limit backend discovery on Windows, especially on hybrid GPU laptops.
use eframe::{egui_wgpu::WgpuSetup, wgpu::Backends, NativeOptions};

pub fn run(options: NativeOptions, create: eframe::AppCreator<'static>) -> eframe::Result<()> {
    let mut pending = Some(create);
    let explicit = std::env::var_os("WGPU_BACKEND").is_some();
    run_with_fallback(options, explicit, |options| {
        let result = eframe::run_native(crate::APP_NAME, options, Box::new(|cc| {
            let create = pending.take().expect("the workspace is created once");
            create(cc)
        }));
        (result, pending.is_some())
    })
}

fn run_with_fallback(
    options: NativeOptions,
    explicit: bool,
    mut start: impl FnMut(NativeOptions) -> (eframe::Result<()>, bool),
) -> eframe::Result<()> {
    if explicit {
        return start(options).0;
    }
    let mut gl = options.clone();
    let WgpuSetup::CreateNew(setup) = &mut gl.wgpu_options.wgpu_setup else {
        return start(options).0;
    };
    setup.instance_descriptor.backends = Backends::GL;

    // eframe's run_and_return reuses the event loop. Only retry a graphics
    // startup error while the original document and app creator are untouched.
    match start(gl) {
        (Err(eframe::Error::Wgpu(err)), true) => {
            eprintln!("OpenGL initialization failed ({err}), retrying automatic selection");
            start(options).0
        }
        (result, _) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> NativeOptions {
        let mut options = NativeOptions::default();
        let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
            panic!("expected eframe to create a device");
        };
        setup.instance_descriptor.backends = Backends::VULKAN;
        options
    }

    fn backends(options: &NativeOptions) -> Backends {
        match &options.wgpu_options.wgpu_setup {
            WgpuSetup::CreateNew(setup) => setup.instance_descriptor.backends,
            WgpuSetup::Existing(_) => panic!("unexpected existing device"),
        }
    }

    fn no_surface() -> eframe::Result<()> {
        Err(eframe::Error::Wgpu(eframe::egui_wgpu::WgpuError::NoSurfaceFormatsAvailable))
    }

    #[test]
    fn startup_failure_retries_once_with_original_options() {
        let mut attempts = Vec::new();
        let result = run_with_fallback(options(), false, |opts| {
            attempts.push(backends(&opts));
            (no_surface(), true)
        });
        assert!(result.is_err());
        assert_eq!(attempts, [Backends::GL, Backends::VULKAN]);
    }

    #[test]
    fn overrides_and_running_sessions_never_restart() {
        for (explicit, pending, expected) in [
            (true, true, Backends::VULKAN),
            (false, false, Backends::GL),
        ] {
            let mut attempts = Vec::new();
            let result = run_with_fallback(options(), explicit, |opts| {
                attempts.push(backends(&opts));
                (no_surface(), pending)
            });
            assert!(result.is_err());
            assert_eq!(attempts, [expected]);
        }
        let mut attempts = Vec::new();
        run_with_fallback(options(), false, |opts| {
            attempts.push(backends(&opts));
            (Ok(()), false)
        }).unwrap();
        assert_eq!(attempts, [Backends::GL]);
    }
}
