//! A JavaScript host supplied by the embedder (`nsh_engine::browser::Host`)
//! runs an app without any JavaScript engine: its operations are written
//! by hand, as a JS turn's would be, and the terminal draws them.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use nsh_core::{
    EventKind, EventPayload, NodeId, Op, Style, StylePatch, StyleValue, Tag,
    animation::Finished,
    element::{JsEvent, ThemeTokens, Tokens},
};
use nsh_engine::{
    Bundle, Environment,
    browser::{self, Host, Services},
};
use nsh_platform_tui::{App, Input};
use ratatui_core::{backend::TestBackend, terminal::Terminal};

use super::app::{pumped_until, surface};

// Even ids, as the JS host allocates them: the core keeps odd ids for itself.
const ROOT: NodeId = nsh_core::ROOT_ID;
const COLUMN: NodeId = 2;
const HELLO: NodeId = 4;
const BUTTON: NodeId = 6;
const COUNT: NodeId = 8;

/// The app's first turn: a text, then a pressable view holding a counter.
/// Each press makes the next turn's `SetText` of the counter.
#[derive(Default)]
struct TinyApp {
    ops: RefCell<Vec<Op>>,
    presses: Cell<u32>,
}

impl TinyApp {
    fn text(&self, id: NodeId, parent: NodeId, text: &str) -> Vec<Op> {
        vec![
            Op::Create { id, tag: Tag::Text },
            Op::CreateText {
                id: id + 100,
                text: text.into(),
            },
            Op::Insert {
                parent: id,
                child: id + 100,
                before: None,
            },
            Op::Insert {
                parent,
                child: id,
                before: None,
            },
        ]
    }
}

impl Host for TinyApp {
    fn initialize(&self, _: Services) -> Result<(), String> {
        let mut column = Style::default();
        column
            .set("flexDirection", StyleValue::Str("column"))
            .unwrap();
        column.set("flexGrow", StyleValue::Number(1.0)).unwrap();
        let mut ops = vec![
            Op::Create {
                id: COLUMN,
                tag: Tag::View,
            },
            Op::SetStyle {
                id: COLUMN,
                style: Box::new(column),
                patch: StylePatch::default(),
            },
            Op::Insert {
                parent: ROOT,
                child: COLUMN,
                before: None,
            },
        ];
        ops.extend(self.text(HELLO, COLUMN, "Hello from the host"));
        ops.push(Op::Create {
            id: BUTTON,
            tag: Tag::View,
        });
        ops.push(Op::Listen {
            id: BUTTON,
            event: EventKind::Press,
            enabled: true,
        });
        ops.push(Op::Insert {
            parent: COLUMN,
            child: BUTTON,
            before: None,
        });
        ops.extend(self.text(COUNT, BUTTON, "Count 0"));
        self.ops.borrow_mut().extend(ops);
        Ok(())
    }
    fn take_ops(&self, out: &mut Vec<Op>) {
        out.append(&mut self.ops.borrow_mut());
    }
    fn dispatch_event(&self, id: NodeId, event: EventKind, _: &EventPayload) {
        if id == BUTTON && event == EventKind::Press {
            let presses = self.presses.get() + 1;
            self.presses.set(presses);
            self.ops.borrow_mut().push(Op::SetText {
                id: COUNT + 100,
                text: format!("Count {presses}"),
            });
        }
    }
    fn deliver(&self, _: JsEvent) {}
    fn bind_list(&self, _: NodeId, _: &[(u32, u32)]) {}
    fn run_posted(&self) {}
    fn has_posted(&self) -> bool {
        false
    }
    fn set_environment(&self, _: &Environment) {}
    fn set_tokens(&self, _: Arc<Tokens>) {}
    fn set_theme_tokens(&self, _: ThemeTokens) {}
    fn take_fonts(&self, _: &mut Vec<String>) {}
    fn wants_frame(&self) -> bool {
        false
    }
    fn run_frame(&self) {}
    fn animations_finished(&self, _: &[Finished]) {}
    fn host_event(&self, _: &str, _: nsh_core::JsonValue) {}
    fn host_reply(&self, _: u64, _: Result<nsh_core::JsonValue, String>) {}
    fn fatal(&self) -> Option<String> {
        None
    }
    fn stop(&self, _: String) {}
}

#[test]
fn a_host_js_app_draws_and_answers_a_press() {
    let host = Rc::new(TinyApp::default());
    let _registration = browser::register(host.clone()).unwrap();
    let (mut view, rx) = surface();
    let mut terminal = Terminal::new(TestBackend::new(40, 6)).unwrap();
    view.load_local(App::Js(Bundle::source(String::new())))
        .unwrap();
    pumped_until(&mut view, &mut terminal, &rx, "Hello from the host");
    pumped_until(&mut view, &mut terminal, &rx, "Count 0");
    for key in ["Tab", "Enter"] {
        view.handle(Input::Key {
            key: key.into(),
            modifiers: Default::default(),
            release: false,
        });
    }
    pumped_until(&mut view, &mut terminal, &rx, "Count 1");
    assert_eq!(host.presses.get(), 1);
}
