use js_sys::{Promise, wasm_bindgen::JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, AddEventListenerOptions, EventTarget};

struct Listeners(AbortController);

impl Drop for Listeners {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The first event or a cancelled task releases every listener in this wait.
pub(super) async fn next(targets: &[(&EventTarget, &str)]) -> JsValue {
    let Ok(controller) = AbortController::new() else {
        return std::future::pending().await;
    };
    let listeners = Listeners(controller);
    let options = AddEventListenerOptions::new();
    options.set_signal(&listeners.0.signal());
    let promise = Promise::new(&mut |resolve, reject| {
        for &(target, name) in targets {
            if let Err(error) = target
                .add_event_listener_with_callback_and_add_event_listener_options(
                    name, &resolve, &options,
                )
            {
                let _ = reject.call1(&JsValue::UNDEFINED, &error);
                break;
            }
        }
    });
    let event = JsFuture::from(promise).await;
    drop(listeners);
    match event {
        Ok(value) => value,
        Err(_) => std::future::pending().await,
    }
}
