//! The Toasts board's two top toasts: a copy notice and a finished agent.

use aval_desktop_core::inbox::{Toast, ToastAction, ToastIcon};

pub fn board_toasts() -> Vec<Toast> {
    let mut copy = Toast::new(ToastIcon::Info, "Resultado copiado");
    copy.sub = Some("12 filas de la tabla del panel 2".into());
    let mut agent = Toast::new(ToastIcon::Done, "builder ha terminado");
    agent.sub = Some("4 archivos · 2 min · 0,62 $".into());
    agent.action = Some(ToastAction {
        label: "Revisar".into(),
        terminal: "t1".into(),
    });
    vec![copy, agent]
}
