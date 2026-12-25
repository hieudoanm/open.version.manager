use std::process::ExitCode;

use ovm_desktop::state::State;
use ovm_desktop::{theme, view};
use rune::{App, AppSpec, Cx, El};

fn view_fn(state: &State, cx: &mut Cx<State>) -> El {
    let kit = theme::linear_kit(state.theme.effective(cx.system_dark()));
    view::view(state, &kit)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    if let Some(shim_args) = ovm_cli::shim_invocation(&args) {
        return ovm_cli::run_from_args(shim_args);
    }

    let spec = AppSpec {
        min_size: Some((980.0, 640.0)),
        ..AppSpec::without_init("OVM Desktop", (1180.0, 760.0), view_fn)
    };
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || State::new(Some(handle))).run();
    ExitCode::SUCCESS
}
