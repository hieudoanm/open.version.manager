use ovm_desktop::state::State;
use ovm_desktop::{theme, view};
use rune::{App, AppSpec, Cx, El};

fn view_fn(state: &State, cx: &mut Cx<State>) -> El {
    let kit = theme::linear_kit(state.theme.effective(cx.system_dark()));
    view::view(state, &kit)
}

fn main() {
    let spec = AppSpec {
        min_size: Some((980.0, 640.0)),
        ..AppSpec::without_init("OVM Desktop", (1180.0, 760.0), view_fn)
    };
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || State::new(Some(handle))).run();
}
